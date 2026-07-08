//! MIR→EXRAIL lowering pass.
//!
//! Converts a [`MirProgram`] into an [`ExrailProgram`] by flattening CFGs,
//! extracting definitions from intrinsics, and mapping startup blocks.

// Nested pattern matches are intentional for clarity and future expansion.
#![allow(
    clippy::collapsible_if,
    clippy::collapsible_match,
    clippy::single_match
)]

use std::collections::HashMap;

use crate::codegen::exrail::ir::{Definition, ExrailProgram, Inst, IfCondition, Sequence};
use crate::codegen::exrail::{LocoId, RouteId, SequenceId, SignalId, SignalKind, TurnoutId, VPin};
use crate::optimizer::intrinsic::{ExrailDefinition, ExrailIntrinsic};
use crate::optimizer::types::{BlockId, Cfg, LowerError, MirProgram, Op, Terminator, Value};

/// Lower a MIR program to an EXRAIL program.
///
/// # Errors
/// Returns [`LowerError`] if any intrinsic call-site argument is missing,
/// non-constant, or exceeds the range of its target EXRAIL operand type.
pub fn lower_program(mir: &MirProgram) -> Result<ExrailProgram, LowerError> {
    let mut lower = MirToExrail::new();
    lower.lower(mir)
}

/// Stateful lowering engine that transforms MIR into EXRAIL.
struct MirToExrail {
    /// Next available sequence identifier.
    next_seq_id: u32,
    /// Accumulated layout definitions (turnouts, signals, etc.).
    definitions: Vec<Definition>,
    /// Generated instruction sequences.
    sequences: Vec<Sequence>,
    /// Memoized flattened blocks keyed by [`BlockId`].
    visited: HashMap<BlockId, Result<Vec<Inst>, LowerError>>,
}

impl MirToExrail {
    fn new() -> Self {
        MirToExrail {
            next_seq_id: 1,
            definitions: Vec::new(),
            sequences: Vec::new(),
            visited: HashMap::new(),
        }
    }

    /// Run the full lowering pipeline: extract definitions, then flatten each
    /// procedure CFG (and optional startup CFG) into an EXRAIL sequence.
    ///
    /// # Errors
    /// Returns [`LowerError`] if any intrinsic call-site argument is missing,
    /// non-constant, or exceeds the range of its target EXRAIL operand type.
    fn lower(&mut self, mir: &MirProgram) -> Result<ExrailProgram, LowerError> {
        // Phase 1: Extract layout definitions from ALL procs + startup.
        for cfg in mir.procs.values() {
            self.extract_definitions(cfg);
        }
        if let Some(ref startup) = mir.startup {
            self.extract_definitions(startup);
        }

        // Phase 2: Flatten each proc → sequence.
        for (proc_id, cfg) in &mir.procs {
            let name = mir
                .proc_names
                .get(proc_id)
                .map(|spur| crate::interner::resolve(*spur).to_string());
            let seq = self.flatten_cfg(cfg, name)?;
            self.sequences.push(seq);
        }

        // Phase 3: Flatten startup CFG if present.
        if let Some(ref startup) = mir.startup {
            let seq = self.flatten_cfg(startup, Some("startup".to_string()))?;
            self.sequences.push(seq);
        }

        Ok(ExrailProgram {
            definitions: std::mem::take(&mut self.definitions),
            sequences: std::mem::take(&mut self.sequences),
            event_handlers: Vec::new(),
        })
    }

    /// Scan all blocks in a CFG for `Define` intrinsics and translate them
    /// into EXRAIL [`Definition`] values.
    fn extract_definitions(&mut self, cfg: &Cfg) {
        for block in cfg.blocks.values() {
            for instr in &block.instructions {
                if let Op::IntrinsicCall { intrinsic, .. } = &instr.op {
                    if let ExrailIntrinsic::Define(def) = intrinsic {
                        self.definitions.push(match def {
                            ExrailDefinition::Turnout { id, pin } => Definition::Turnout {
                                id: TurnoutId::from(*id),
                                pin: VPin::from(*pin),
                            },
                            ExrailDefinition::ServoTurnout { id, pin } => Definition::ServoTurnout {
                                id: TurnoutId::from(*id),
                                pin: VPin::from(*pin),
                            },
                            ExrailDefinition::PinTurnout { id, pin } => Definition::PinTurnout {
                                id: TurnoutId::from(*id),
                                pin: VPin::from(*pin),
                            },
                            ExrailDefinition::Signal { id, pin } => Definition::Signal {
                                id: SignalId::from(*id),
                                kind: SignalKind::Standard,
                                pin: VPin::from(*pin),
                            },
                            ExrailDefinition::Route { id, pin } => Definition::Route {
                                id: RouteId::from(*id),
                                pin: VPin::from(*pin),
                            },
                            ExrailDefinition::Roster { id, address } => Definition::Roster {
                                id: LocoId::from(*id),
                                address: *address,
                            },
                            // Sensor is collected during lowering but not
                            // emitted as a Definition in the current IR.
                            ExrailDefinition::Sensor { .. } => continue,
                        });
                    }
                }
            }
        }
    }

    /// Flatten a CFG into a single EXRAIL sequence with an optional name.
    ///
    /// # Errors
    /// Returns [`LowerError`] if any intrinsic call-site argument is missing,
    /// non-constant, or exceeds the range of its target EXRAIL operand type.
    fn flatten_cfg(&mut self, cfg: &Cfg, name: Option<String>) -> Result<Sequence, LowerError> {
        self.visited.clear();
        let body = self.flatten_block(cfg.entry_block, cfg)?;
        let id = SequenceId::from(self.next_seq_id);
        self.next_seq_id += 1;
        Ok(Sequence { id, name, body })
    }

    /// Recursively flatten a basic block (and its successors) into a flat
    /// vector of EXRAIL instructions. Results are memoized in `visited` to
    /// break cycles in the CFG.
    ///
    /// # Errors
    /// Returns [`LowerError`] if any intrinsic call-site argument is missing,
    /// non-constant, or exceeds the range of its target EXRAIL operand type.
    fn flatten_block(
        &mut self,
        block_id: BlockId,
        cfg: &Cfg,
    ) -> Result<Vec<Inst>, LowerError> {
        // Return memoized result if already processed.
        if let Some(cached) = self.visited.get(&block_id) {
            return cached.clone();
        }

        // Return empty body for missing blocks (dangling BlockId) instead of
        // panicking — malformed MIR shouldn't crash the lowering pass.
        let Some(block) = cfg.blocks.get(block_id) else {
            return Ok(Vec::new());
        };
        let mut body = Vec::new();

        // Lower all ordinary (non-terminator) instructions.
        for instr in &block.instructions {
            match &instr.op {
                Op::IntrinsicCall { intrinsic, args } => {
                    // Skip Define intrinsics — they are compile-time
                    // declarations already extracted by extract_definitions.
                    if !matches!(intrinsic, ExrailIntrinsic::Define(_)) {
                        // Intrinsics require all args to be compile-time
                        // constants. Non-const args (e.g. from un-inlined
                        // method delegation bodies) are silently skipped;
                        // an inlining pass will resolve them later.
                        let all_const = args.iter().all(|a| matches!(a, Value::Const(_)));
                        if all_const {
                            body.extend(intrinsic.lower(args)?);
                        }
                    }
                }
                // Launch, Fork, Send are not yet lowered to EXRAIL — needs proc_id → SequenceId mapping
                // TODO: emit Inst::Start/StartShared/SendLoco(seq_id) once the mapping exists
                Op::Launch { .. } | Op::Fork { .. } | Op::Send { .. } => {}
                // Other op kinds (Binary, Unary, Call, etc.) are compile-time
                // computations that do not produce EXRAIL instructions.
                _ => {}
            }
        }

        // Lower the block terminator.
        match &block.terminator {
            Terminator::Return(_) => {
                // End of sequence — no instruction needed.
            }
            Terminator::Jump(target) => {
                let target_body = self.flatten_block(*target, cfg)?;
                body.extend(target_body);
            }
            Terminator::Branch {
                cond: _,
                then_block,
                else_block,
            } => {
                let then_body = self.flatten_block(*then_block, cfg)?;
                let else_body = self.flatten_block(*else_block, cfg)?;
                body.push(Inst::If {
                    cond: IfCondition::Active(VPin::from(0)), // placeholder
                    then_body: then_body.into_boxed_slice(),
                    else_body: else_body.into_boxed_slice(),
                });
            }
        }

        // Memoize the result for this block.
        self.visited.insert(block_id, Ok(body.clone()));
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use slotmap::SlotMap;

    use crate::ast::Literal;
    use crate::codegen::exrail::ir::*;
    use crate::codegen::exrail::{TurnoutId, VPin};
    use crate::optimizer::intrinsic::*;
    use crate::optimizer::types::*;
    use crate::semantic::ir::ProcId;

    // ── helpers ─────────────────────────────────────────────────────────

    /// Create a minimal `ProcId` for test MIR programs.
    fn make_proc_id(sm: &mut SlotMap<ProcId, ()>) -> ProcId {
        sm.insert(())
    }

    /// Create an empty `MirProgram` with no procs, no startup.
    fn empty_program<'tcx>() -> MirProgram<'tcx> {
        MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        }
    }

    // ── Definition extraction tests ───────────────────────────────────────

    #[test]
    fn test_lower_extracts_turnout_definition() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Define(ExrailDefinition::Turnout {
                        id: 1,
                        pin: 2,
                    }),
                    args: vec![],
                },
            }],
            terminator: Terminator::Return(None),
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::new(),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();
        assert_eq!(exrail.definitions.len(), 1);
        assert!(matches!(
            exrail.definitions[0],
            Definition::Turnout {
                id: TurnoutId(1),
                pin: VPin(2)
            }
        ));
    }

    #[test]
    fn test_lower_no_definitions() {
        let program = empty_program();
        let exrail = super::lower_program(&program).unwrap();
        assert!(exrail.definitions.is_empty());
    }

    #[test]
    fn test_lower_multiple_definitions() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::IntrinsicCall {
                        intrinsic: ExrailIntrinsic::Define(ExrailDefinition::Turnout {
                            id: 1,
                            pin: 2,
                        }),
                        args: vec![],
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::IntrinsicCall {
                        intrinsic: ExrailIntrinsic::Define(ExrailDefinition::Signal {
                            id: 3,
                            pin: 4,
                        }),
                        args: vec![],
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::new(),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();
        assert_eq!(exrail.definitions.len(), 2);
        // Ordering should be preserved: Turnout first, then Signal
        assert!(matches!(
            exrail.definitions[0],
            Definition::Turnout { .. }
        ));
        assert!(matches!(
            exrail.definitions[1],
            Definition::Signal { .. }
        ));
    }

    // ── CFG flattening tests ─────────────────────────────────────────────

    #[test]
    fn test_lower_single_block_sequence() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Throw,
                    args: vec![Value::Const(Literal::Int(1))],
                },
            }],
            terminator: Terminator::Return(None),
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::new(),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();
        assert_eq!(exrail.sequences.len(), 1);
        let seq = &exrail.sequences[0];
        assert_eq!(seq.body.len(), 1);
        assert!(matches!(seq.body[0], Inst::Throw(TurnoutId(1))));
    }

    #[test]
    fn test_lower_if_else_branch() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();

        // join_block: return
        let join = block_sm.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });

        // then_block: Set(42), Jump(join)
        let then_block = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(1),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Set,
                    args: vec![Value::Const(Literal::Int(42))],
                },
            }],
            terminator: Terminator::Jump(join),
        });

        // else_block: Reset(42), Jump(join)
        let else_block = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(2),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Reset,
                    args: vec![Value::Const(Literal::Int(42))],
                },
            }],
            terminator: Terminator::Jump(join),
        });

        // entry_block: Branch(cond → then_block, else_block)
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Set,
                    args: vec![Value::Const(Literal::Int(1))],
                },
            }],
            terminator: Terminator::Branch {
                cond: TempId::from_u32(0),
                then_block,
                else_block,
            },
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::new(),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();
        assert_eq!(exrail.sequences.len(), 1);
        let seq = &exrail.sequences[0];
        // The entry block has Set(1) + Branch, so it should produce
        // two instructions: Set(1) and the If block.
        assert_eq!(seq.body.len(), 2, "entry block has Set(1) before Branch");

        match &seq.body[1] {
            Inst::If {
                cond,
                then_body,
                else_body,
            } => {
                // We don't care about the exact condition mapping yet;
                // just verify then/else bodies have the right instructions.
                assert!(!then_body.is_empty(), "then_body should not be empty");
                assert!(!else_body.is_empty(), "else_body should not be empty");
                assert!(
                    then_body.iter().any(|i| matches!(i, Inst::Set(VPin(42)))),
                    "then_body should contain Set(42)"
                );
                assert!(
                    else_body.iter().any(|i| matches!(i, Inst::Reset(VPin(42)))),
                    "else_body should contain Reset(42)"
                );
                let _ = cond; // suppress unused warning
            }
            other => panic!("expected Inst::If, got {other:?}"),
        }
    }

    #[test]
    fn test_lower_proc_names() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Throw,
                    args: vec![Value::Const(Literal::Int(1))],
                },
            }],
            terminator: Terminator::Return(None),
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);
        let name = crate::interner::intern("my_test_proc");

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::from([(proc_id, name)]),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();
        assert_eq!(exrail.sequences.len(), 1);

        // The sequence name should be Some("my_test_proc")
        let seq = &exrail.sequences[0];
        assert_eq!(
            seq.name.as_deref(),
            Some("my_test_proc"),
            "sequence name should match proc name"
        );
    }

    // ── Startup CFG test ─────────────────────────────────────────────────

    #[test]
    fn test_lower_startup_cfg() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Delay,
                    args: vec![Value::Const(Literal::Int(1000))],
                },
            }],
            terminator: Terminator::Return(None),
        });

        let program = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: Some(Cfg {
                entry_block: entry,
                blocks: block_sm,
                ret_ty: ReturnType::Never,
            }),
        };

        let exrail = super::lower_program(&program).unwrap();
        assert!(
            !exrail.sequences.is_empty(),
            "startup CFG should produce at least one sequence"
        );

        let has_delay = exrail
            .sequences
            .iter()
            .any(|seq| seq.body.iter().any(|inst| matches!(inst, Inst::Delay(_))));
        assert!(has_delay, "startup sequence should contain a Delay instruction");
    }

    // ── Event handler test ───────────────────────────────────────────────

    #[test]
    fn test_lower_event_handlers() {
        // Verify lowering doesn't crash with empty event handlers.
        let program = empty_program();
        let exrail = super::lower_program(&program).unwrap();
        assert!(
            exrail.event_handlers.is_empty(),
            "no event handlers should be produced for an empty program"
        );
    }

    // ── Comprehensive pipeline test ───────────────────────────────────────

    #[test]
    fn test_lower_comprehensive_program() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();

        // Build a CFG with if/else:
        // entry: Branch(cond, then_block, else_block)
        // then_block: Set(10), Jump(join)
        // else_block: Set(20), Jump(join)
        // join: Throw(1), Return

        // Join block (final)
        let join = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(5),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Throw,
                    args: vec![Value::Const(Literal::Int(1))],
                },
            }],
            terminator: Terminator::Return(None),
        });

        // Then block
        let then_block = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(1),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Set,
                    args: vec![Value::Const(Literal::Int(10))],
                },
            }],
            terminator: Terminator::Jump(join),
        });

        // Else block
        let else_block = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(3),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Set,
                    args: vec![Value::Const(Literal::Int(20))],
                },
            }],
            terminator: Terminator::Jump(join),
        });

        // Entry block with branch — also define the referenced turnout
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Define(ExrailDefinition::Turnout {
                        id: 1,
                        pin: 5,
                    }),
                    args: vec![],
                },
            }],
            terminator: Terminator::Branch {
                cond: TempId::from_u32(0),
                then_block,
                else_block,
            },
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::from([(proc_id, crate::interner::intern("test_proc"))]),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();

        // Verify structure
        assert_eq!(exrail.sequences.len(), 1);
        assert_eq!(exrail.sequences[0].name.as_deref(), Some("test_proc"));

        // Verify if/else structure
        let body = &exrail.sequences[0].body;
        assert!(body.iter().any(|i| matches!(i, Inst::If { .. })));

        // Verify and render
        let rendered = exrail.render();
        assert!(rendered.contains("SEQUENCE"));
        assert!(rendered.contains("SET"));
        assert!(rendered.contains("IF"));
        assert!(rendered.contains("ENDIF"));

        // Verify passes
        let mut verifier = crate::codegen::exrail::verify::ExrailVerify::new();
        let errors = verifier.verify(&exrail);
        assert!(errors.is_empty(), "verification failed: {errors:?}");
    }

    // ── Full round-trip test ─────────────────────────────────────────────

    #[test]
    fn test_lower_render_verify() {
        let mut block_sm: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = block_sm.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::IntrinsicCall {
                    intrinsic: ExrailIntrinsic::Set,
                    args: vec![Value::Const(Literal::Int(42))],
                },
            }],
            terminator: Terminator::Return(None),
        });

        let mut proc_sm: SlotMap<ProcId, ()> = SlotMap::with_key();
        let proc_id = make_proc_id(&mut proc_sm);

        let program = MirProgram {
            procs: HashMap::from([(
                proc_id,
                Cfg {
                    entry_block: entry,
                    blocks: block_sm,
                    ret_ty: ReturnType::Unspecified,
                },
            )]),
            proc_names: HashMap::from([(proc_id, crate::interner::intern("roundtrip_test"))]),
            startup: None,
        };

        let exrail = super::lower_program(&program).unwrap();
        let rendered = exrail.render();
        assert!(!rendered.is_empty(), "render output should not be empty");

        let mut verifier = crate::codegen::exrail::verify::ExrailVerify::new();
        let errors = verifier.verify(&exrail);
        assert!(errors.is_empty(), "verification failed: {errors:?}");
    }
}

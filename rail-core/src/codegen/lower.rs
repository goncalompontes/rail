//! MIR-to-EXRAIL lowering.
//!
//! This module transforms an optimized [`MirProgram`] into an [`ExrailProgram`]
//! by walking the control-flow graph of each procedure (or the startup block)
//! and emitting EXRAIL statements for each instruction.
//!
//! Phase 11 guarantees that all `Op::Call` are inlined and all `Value::Temp`
//! are resolved to `Value::Const`, so the lowerer only needs to handle:
//!
//! - Runtime operations: `Op::Binary`, `Op::Copy`
//! - Intrinsic method calls: `Op::MethodCall` (dispatched by method name)
//! - Composite construction: `Op::MakeComposite` → device declarations
//! - Field accesses: `Op::Field` (resolved at compile time, no-op in EXRAIL)

use std::collections::HashSet;

use lasso::Spur;

use crate::ast::{BinaryOp, Literal};
use crate::codegen::exrail::{ExrailBlock, ExrailBlockKind, ExrailProgram, ExrailStmt};
use crate::interner;
use crate::optimizer::mir::{
    BlockId, Cfg, Instruction, MirProgram, Op, Terminator, Value,
};

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Lower an entire optimized [`MirProgram`] into an [`ExrailProgram`].
///
/// This is the top-level entry point for codegen.  It processes the startup
/// block and every procedure, emitting EXRAIL blocks for each.
#[must_use]
pub fn lower_program(mir: &MirProgram<'_>) -> ExrailProgram {
    let mut blocks = Vec::new();

    // Lower the startup block (if present) into an initialisation sequence.
    if let Some(ref startup) = mir.startup {
        blocks.push(lower_startup(startup));
    }

    // TODO: lower procedure CFGs into AUTOMATION blocks when procedure calls
    // are fully lowered to EXRAIL event handlers.

    // Add a main entry sequence (empty wrapper for now — will be populated
    // as more of the lowering pipeline is implemented).
    blocks.push(ExrailBlock {
        kind: ExrailBlockKind::Sequence,
        name: "main".into(),
        stmts: vec![ExrailStmt::Done],
    });

    ExrailProgram { blocks }
}

// ---------------------------------------------------------------------------
// Startup lowering
// ---------------------------------------------------------------------------

/// Lower the startup block CFG into a linear EXRAIL sequence.
///
/// The startup block is a `SEQUENCE(init)` that runs once when the DCC-EX
/// `CommandStation` boots.  The CFG is linearised by following [`Jump`]
/// terminators.
///
/// [`Jump`]: Terminator::Jump
#[must_use]
pub fn lower_startup(cfg: &Cfg<'_>) -> ExrailBlock {
    let mut stmts = Vec::new();
    let mut visited: HashSet<BlockId> = HashSet::new();
    let mut current = cfg.entry_block;

    loop {
        // Safety guard: prevent infinite loops from malformed CFGs.
        if !visited.insert(current) {
            // Already visited this block — cycle detected.  Emit Done and bail.
            stmts.push(ExrailStmt::Done);
            break;
        }

        let block = &cfg.blocks[current];

        // Lower every instruction in this block.
        for instr in &block.instructions {
            stmts.push(lower_instruction(instr));
        }

        // Handle the terminator to determine next block.
        match &block.terminator {
            Terminator::Jump(next) => {
                current = *next;
                // Continue the loop to process the next block.
            }
            Terminator::Return(_) => {
                stmts.push(ExrailStmt::Done);
                break;
            }
            Terminator::Branch {
                cond, then_block, ..
            } => {
                // Branching in the startup block is unusual after optimisation.
                // Emit a placeholder IF — the full branching lowering will be
                // implemented when structural control flow is required.
                stmts.push(ExrailStmt::If(cond.0, vec![], vec![]));
                // Follow the `then` path (arbitrary choice for linearisation).
                // We only do this so the lowering doesn't lose blocks entirely.
                current = *then_block;
            }
        }
    }

    ExrailBlock {
        kind: ExrailBlockKind::Sequence,
        name: "init".into(),
        stmts,
    }
}

// ---------------------------------------------------------------------------
// Instruction lowering
// ---------------------------------------------------------------------------

/// Lower a single MIR instruction to an EXRAIL statement.
///
/// Intrinsic method calls are dispatched via [`lower_intrinsic`]; all other
/// operations are either lowered directly or stubbed out.
fn lower_instruction(instr: &Instruction<'_>) -> ExrailStmt {
    match &instr.op {
        Op::Binary { op, lhs, rhs } => lower_binary(*op, lhs, rhs),
        Op::Copy(val) => lower_copy(val),
        Op::MethodCall {
            method, args, ..
        } => lower_intrinsic(*method, args),
        Op::MakeComposite { ty, args } => lower_composite_init(ty, args),
        // Field accesses, calls, and unary ops are resolved/folded during
        // optimisation — no EXRAIL representation for any of them.
        Op::Field { .. } | Op::Call { .. } | Op::Unary { .. } => ExrailStmt::Done,
    }
}

// ---------------------------------------------------------------------------
// Intrinsic dispatch
// ---------------------------------------------------------------------------

/// Dispatch an intrinsic method call to the corresponding EXRAIL statement.
///
/// The `method` [`Spur`] is resolved to its string name and matched against
/// the known set of built-in EXRAIL intrinsics.
fn lower_intrinsic(method: Spur, args: &[Value<'_>]) -> ExrailStmt {
    let name = interner::resolve(method);
    match name {
        // Pin control — SET/RESET
        "on" if args.len() == 1 => {
            ExrailStmt::Set(extract_vpin(&args[0]), None)
        }
        "off" if args.len() == 1 => {
            ExrailStmt::Reset(extract_vpin(&args[0]), None)
        }

        // Turnout — THROW/CLOSE
        "throw" if args.len() == 1 => {
            ExrailStmt::Throw(extract_vpin(&args[0]))
        }
        "close" if args.len() == 1 => {
            ExrailStmt::Close(extract_vpin(&args[0]))
        }

        // Timing
        "delay" if args.len() == 1 => {
            ExrailStmt::Delay(extract_int(&args[0]) as u64)
        }

        // Sensor
        "wait_until_active" if args.len() == 1 => {
            ExrailStmt::If(extract_vpin(&args[0]), vec![], vec![])
        }

        // DCC speed: SPEED(n) — loco speed 0-127
        "speed" if args.len() == 1 => {
            ExrailStmt::Speed(extract_int(&args[0]) as u8)
        }
        // Loco direction
        "fwd" if args.len() == 1 => {
            ExrailStmt::Fwd(extract_int(&args[0]) as u8)
        }
        "rev" if args.len() == 1 => {
            ExrailStmt::Rev(extract_int(&args[0]) as u8)
        }

        // DCC stop
        "stop" if args.is_empty() => {
            ExrailStmt::Stop
        }

        // Signal aspects — RED/AMBER/GREEN
        "red" if args.len() == 1 => {
            ExrailStmt::Red(extract_vpin(&args[0]))
        }
        "amber" if args.len() == 1 => {
            ExrailStmt::Amber(extract_vpin(&args[0]))
        }
        "green" if args.len() == 1 => {
            ExrailStmt::Green(extract_vpin(&args[0]))
        }

        // Stub: set(pos) — maps to SERVO or WRITE depending on device type.
        // Currently emits Write(vpin, pos) until proper servo/device disambiguation.
        "set" if args.len() == 2 => {
            ExrailStmt::Write(extract_vpin(&args[0]), extract_int(&args[1]) as u16)
        }

        // NOTE: Unknown intrinsic names are silently ignored (emit Done).
        // Future work: add a warning diagnostic for unrecognized intrinsic names
        // to catch typos in #[intrinsic("...")] annotations.
        _ => ExrailStmt::Done,
    }
}

// ---------------------------------------------------------------------------
// Binary op lowering
// ---------------------------------------------------------------------------

/// Lower a binary operation to an EXRAIL statement.
///
/// Most binary operations on constants are folded by the optimiser.  This
/// handles the remaining cases (e.g. comparisons used as branch conditions).
fn lower_binary(op: BinaryOp, _lhs: &Value<'_>, _rhs: &Value<'_>) -> ExrailStmt {
    match op {
        // Equality produces a boolean that may feed a Branch terminator.
        // The actual comparison happens in EXRAIL via IF().
        BinaryOp::Eq
        | BinaryOp::Ne
        | BinaryOp::Lt
        | BinaryOp::Gt
        | BinaryOp::Le
        | BinaryOp::Ge
        | BinaryOp::Add
        | BinaryOp::Sub
        | BinaryOp::And
        | BinaryOp::Or => {
            // All binary ops are expected to be folded by the optimiser.
            // If not, emit a no-op — the Branch terminator handles control flow.
            ExrailStmt::Done
        }
    }
}

/// Lower a `Copy` of a constant value to an EXRAIL statement.
///
/// Copies of constants are typically dead-code eliminated.  This handles
/// any that remain (e.g. return values).
fn lower_copy(val: &Value<'_>) -> ExrailStmt {
    match val {
        // All constant values and temp references are no-ops in EXRAIL.
        // Temp references should not appear after Phase 11 optimisation.
        Value::Const(
            Literal::Int(_) | Literal::Float(_) | Literal::Bool(_) | Literal::String(_) | Literal::Unit,
        )
        | Value::Temp(_, _) => ExrailStmt::Done,
    }
}

// ---------------------------------------------------------------------------
// Composite / binding lowering (stubs)
// ---------------------------------------------------------------------------

/// Lower a binding to its EXRAIL declaration(s).
///
/// Bindings are handled during composite lowering — this stub returns an
/// empty set of statements.  Full binding lowering will be implemented as
/// part of the composite lowering pass.
#[must_use]
pub fn lower_binding(_name: Spur, _cfg: &Cfg<'_>) -> Vec<ExrailStmt> {
    vec![]
}

/// Lower a `MakeComposite` instruction to EXRAIL device declarations.
///
/// Composite construction (e.g. `new Pin(22)` or `new Turnout(5)`) emits
/// the appropriate EXRAIL variable declaration or device setup statement.
///
/// This is a stub that returns a no-op until composite device lowering
/// is fully implemented.
fn lower_composite_init(_ty: crate::semantic::type_check::Ty<'_>, _args: &[Value<'_>]) -> ExrailStmt {
    ExrailStmt::Done
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Extract a virtual pin number from a [`Value`].
///
/// Returns `0` for non-constant or non-integer values as a safe default.
fn extract_vpin(val: &Value<'_>) -> u32 {
    match val {
        Value::Const(Literal::Int(n)) => *n as u32,
        _ => 0,
    }
}

/// Extract an integer from a [`Value`].
///
/// Returns `0` for non-constant or non-integer values as a safe default.
fn extract_int(val: &Value<'_>) -> i64 {
    match val {
        Value::Const(Literal::Int(n)) => *n,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BinaryOp, Literal};
    use crate::codegen::exrail::{ExrailBlockKind, ExrailStmt};
    use crate::interner;
    use crate::optimizer::mir::{BasicBlock, Cfg, Instruction, Op, TempId, Terminator, Value};
    use slotmap::SlotMap;
    use std::collections::HashMap;
    use crate::optimizer::mir::BlockId;

    // -----------------------------------------------------------------------
    // lower_instruction tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_lower_copy_const_int() {
        let instr = Instruction {
            dst: TempId(0),
            op: Op::Copy(Value::Const(Literal::Int(42))),
        };
        assert_eq!(lower_instruction(&instr), ExrailStmt::Done);
    }

    #[test]
    fn test_lower_copy_const_unit() {
        let instr = Instruction {
            dst: TempId(0),
            op: Op::Copy(Value::Const(Literal::Unit)),
        };
        assert_eq!(lower_instruction(&instr), ExrailStmt::Done);
    }

    #[test]
    fn test_lower_binary_add() {
        let instr = Instruction {
            dst: TempId(0),
            op: Op::Binary {
                op: BinaryOp::Add,
                lhs: Value::Const(Literal::Int(1)),
                rhs: Value::Const(Literal::Int(2)),
            },
        };
        // Binary ops are expected to be constant-folded; emit Done.
        assert_eq!(lower_instruction(&instr), ExrailStmt::Done);
    }

    #[test]
    fn test_lower_binary_eq() {
        let instr = Instruction {
            dst: TempId(0),
            op: Op::Binary {
                op: BinaryOp::Eq,
                lhs: Value::Const(Literal::Int(1)),
                rhs: Value::Const(Literal::Int(2)),
            },
        };
        assert_eq!(lower_instruction(&instr), ExrailStmt::Done);
    }

    #[test]
    fn test_lower_field() {
        let instr = Instruction {
            dst: TempId(0),
            op: Op::Field {
                receiver: Value::Const(Literal::Unit),
                name: interner::intern("x"),
            },
        };
        // Fields resolve at compile time.
        assert_eq!(lower_instruction(&instr), ExrailStmt::Done);
    }

    #[test]
    fn test_lower_call() {
        let mut proc_ids: slotmap::SlotMap<crate::semantic::ir::ProcId, ()> =
            slotmap::SlotMap::with_key();
        let callee = proc_ids.insert(());
        let instr = Instruction {
            dst: TempId(0),
            op: Op::Call {
                callee,
                args: vec![],
            },
        };
        // Calls should be inlined by Phase 11.
        assert_eq!(lower_instruction(&instr), ExrailStmt::Done);
    }

    // -----------------------------------------------------------------------
    // Intrinsic dispatch tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_intrinsic_pin_on() {
        let stmt = lower_intrinsic(interner::intern("on"), &[Value::Const(Literal::Int(22))]);
        assert_eq!(stmt, ExrailStmt::Set(22, None));
    }

    #[test]
    fn test_intrinsic_pin_off() {
        let stmt = lower_intrinsic(interner::intern("off"), &[Value::Const(Literal::Int(23))]);
        assert_eq!(stmt, ExrailStmt::Reset(23, None));
    }

    #[test]
    fn test_intrinsic_delay() {
        let stmt = lower_intrinsic(interner::intern("delay"), &[Value::Const(Literal::Int(1000))]);
        assert_eq!(stmt, ExrailStmt::Delay(1000));
    }

    #[test]
    fn test_intrinsic_unknown() {
        let stmt = lower_intrinsic(
            interner::intern("nonexistent"),
            &[Value::Const(Literal::Int(1))],
        );
        assert_eq!(stmt, ExrailStmt::Done);
    }

    #[test]
    fn test_intrinsic_turnout_throw() {
        let stmt = lower_intrinsic(interner::intern("throw"), &[Value::Const(Literal::Int(5))]);
        assert_eq!(stmt, ExrailStmt::Throw(5));
    }

    #[test]
    fn test_intrinsic_turnout_close() {
        let stmt = lower_intrinsic(interner::intern("close"), &[Value::Const(Literal::Int(5))]);
        assert_eq!(stmt, ExrailStmt::Close(5));
    }

    #[test]
    fn test_intrinsic_signal_red() {
        let stmt = lower_intrinsic(interner::intern("red"), &[Value::Const(Literal::Int(3))]);
        assert_eq!(stmt, ExrailStmt::Red(3));
    }

    #[test]
    fn test_intrinsic_signal_green() {
        let stmt = lower_intrinsic(interner::intern("green"), &[Value::Const(Literal::Int(3))]);
        assert_eq!(stmt, ExrailStmt::Green(3));
    }

    // -----------------------------------------------------------------------
    // Startup lowering tests
    // -----------------------------------------------------------------------

    /// Build a simple single-block CFG with the given instructions and a
    /// `Return` terminator.
    fn single_block_cfg<'a>(
        instructions: Vec<Instruction<'a>>,
    ) -> Cfg<'a> {
        let mut blocks: SlotMap<BlockId, BasicBlock<'a>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions,
            terminator: Terminator::Return(None),
        });
        Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        }
    }

    #[test]
    fn test_lower_startup_empty() {
        let cfg = single_block_cfg(vec![]);
        let block = lower_startup(&cfg);
        assert_eq!(block.kind, ExrailBlockKind::Sequence);
        assert_eq!(block.name, "init");
        // Empty block produces just the DONE terminator.
        assert_eq!(block.stmts, vec![ExrailStmt::Done]);
    }

    #[test]
    fn test_lower_startup_with_delay() {
        let cfg = single_block_cfg(vec![
            Instruction {
                dst: TempId(0),
                op: Op::MethodCall {
                    receiver: Value::Const(Literal::Unit),
                    method: interner::intern("delay"),
                    args: vec![Value::Const(Literal::Int(500))],
                },
            },
        ]);
        let block = lower_startup(&cfg);
        assert_eq!(
            block.stmts,
            vec![ExrailStmt::Delay(500), ExrailStmt::Done]
        );
    }

    #[test]
    fn test_lower_startup_jump_chain() {
        // Build a two-block chain: block0 → Jump(block1) → block1 → Return
        let mut blocks: SlotMap<BlockId, BasicBlock> = SlotMap::with_key();
        let block1 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId(0),
                op: Op::MethodCall {
                    receiver: Value::Const(Literal::Unit),
                    method: interner::intern("off"),
                    args: vec![Value::Const(Literal::Int(10))],
                },
            }],
            terminator: Terminator::Return(None),
        });
        let block0 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId(0),
                op: Op::MethodCall {
                    receiver: Value::Const(Literal::Unit),
                    method: interner::intern("on"),
                    args: vec![Value::Const(Literal::Int(5))],
                },
            }],
            terminator: Terminator::Jump(block1),
        });
        let cfg = Cfg {
            entry_block: block0,
            blocks,
            ret_ty: None,
        };

        let block = lower_startup(&cfg);
        assert_eq!(
            block.stmts,
            vec![
                ExrailStmt::Set(5, None),
                ExrailStmt::Reset(10, None),
                ExrailStmt::Done,
            ]
        );
    }

    // -----------------------------------------------------------------------
    // lower_program tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_lower_program_empty() {
        let mir = MirProgram {
            procs: std::collections::HashMap::new(),
            proc_names: std::collections::HashMap::new(),
            startup: None,
        };
        let prog = lower_program(&mir);
        assert_eq!(prog.blocks.len(), 1);
        assert_eq!(prog.blocks[0].kind, ExrailBlockKind::Sequence);
        assert_eq!(prog.blocks[0].name, "main");
    }

    #[test]
    fn test_lower_program_with_startup() {
        let startup_cfg = single_block_cfg(vec![Instruction {
            dst: TempId(0),
            op: Op::MethodCall {
                receiver: Value::Const(Literal::Unit),
                method: interner::intern("on"),
                args: vec![Value::Const(Literal::Int(22))],
            },
        }]);
        let mir = MirProgram {
            procs: std::collections::HashMap::new(),
            proc_names: std::collections::HashMap::new(),
            startup: Some(startup_cfg),
        };
        let prog = lower_program(&mir);
        // startup block + main block
        assert_eq!(prog.blocks.len(), 2);

        // startup block should have the SET(22) instruction
        assert_eq!(prog.blocks[0].kind, ExrailBlockKind::Sequence);
        assert_eq!(prog.blocks[0].name, "init");
        assert_eq!(prog.blocks[0].stmts, vec![ExrailStmt::Set(22, None), ExrailStmt::Done]);
    }

    // -----------------------------------------------------------------------
    // Helper tests
    // -----------------------------------------------------------------------

    #[test]
    fn test_extract_vpin_from_const() {
        assert_eq!(extract_vpin(&Value::Const(Literal::Int(42))), 42);
    }

    #[test]
    fn test_extract_vpin_from_non_int() {
        assert_eq!(extract_vpin(&Value::Const(Literal::Bool(true))), 0);
    }

    #[test]
    fn test_extract_int_from_const() {
        assert_eq!(extract_int(&Value::Const(Literal::Int(1000))), 1000);
    }

    #[test]
    fn test_extract_int_from_non_int() {
        assert_eq!(extract_int(&Value::Const(Literal::Unit)), 0);
    }

    // -----------------------------------------------------------------------
    // Lower program output format tests (Step 12/13)
    // -----------------------------------------------------------------------

    #[test]
    fn test_lower_program_includes_header() {
        let mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        let prog = lower_program(&mir);
        let output = prog.to_string();
        assert!(output.contains("#include \"EXRAIL.h\""));
    }

    #[test]
    fn test_exrail_output_format() {
        let mut blocks: SlotMap<BlockId, BasicBlock> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::MethodCall {
                        method: interner::intern("on"),
                        args: vec![Value::Const(Literal::Int(22))],
                        receiver: Value::Const(Literal::Unit),
                    },
                },
                Instruction {
                    dst: TempId(1),
                    op: Op::MethodCall {
                        method: interner::intern("delay"),
                        args: vec![Value::Const(Literal::Int(500))],
                        receiver: Value::Const(Literal::Unit),
                    },
                },
                Instruction {
                    dst: TempId(2),
                    op: Op::MethodCall {
                        method: interner::intern("off"),
                        args: vec![Value::Const(Literal::Int(22))],
                        receiver: Value::Const(Literal::Unit),
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };
        let mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: Some(cfg),
        };
        let prog = lower_program(&mir);
        let output = prog.to_string();

        // Check structure
        assert!(output.contains("#include \"EXRAIL.h\""));
        assert!(output.contains("SEQUENCE(init)"));
        assert!(output.contains("SET(22)"));
        assert!(output.contains("DELAY(500)"));
        assert!(output.contains("RESET(22)"));
        assert!(output.contains("DONE"));
    }
}

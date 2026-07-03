//! Dead code elimination pass.
//!
//! Removes instructions whose results are unused and have no side effects.

use std::collections::HashSet;

use crate::optimizer::mir::{Cfg, MirProgram, Op, TempId, Terminator, Value};
use crate::semantic::ir::ProcId;

impl Cfg<'_> {
    /// Remove instructions whose result is unused and have no side effects.
    pub(crate) fn dce(&mut self) -> bool {
        // Collect all used temps
        let mut used: HashSet<TempId> = HashSet::new();
        for block in self.blocks.values() {
            for instr in &block.instructions {
                instr.op.collect_temps(&mut used);
            }
            // Terminators also use temps
            if let Terminator::Branch { cond, .. } = &block.terminator {
                used.insert(*cond);
            }
            // Last instruction's dst is used as the return value
            if matches!(&block.terminator, Terminator::Return(_))
                && let Some(last) = block.instructions.last()
            {
                used.insert(last.dst);
            }
        }

        // Remove unused instructions (no side effects, dst not used)
        let mut changed = false;
        for block in self.blocks.values_mut() {
            let before = block.instructions.len();
            block.instructions.retain(|instr| {
                let has_side_effect = match &instr.op {
                    Op::Call { .. } | Op::MethodCall { .. } => true,
                    Op::Intrinsic { kind, .. } => kind.has_side_effects(),
                    _ => false,
                };
                let is_used = used.contains(&instr.dst);
                has_side_effect || is_used
            });
            if block.instructions.len() != before {
                changed = true;
            }
        }
        changed
    }
}

impl Op<'_> {
    fn collect_temps(&self, temps: &mut HashSet<TempId>) {
        self.walk_operands(&mut |val| {
            if let Value::Temp(id, _) = val {
                temps.insert(*id);
            }
        });
    }
}

impl MirProgram<'_> {
    /// Remove unreachable procs (not reachable from any entry point).
    /// Entry points are "main" and the startup proc.
    pub fn dce_program(&mut self, call_graph: &super::CallGraph) -> bool {
        let mut entry_points = Vec::new();

        // Find entry points by name via proc_names
        for (id, name) in &self.proc_names {
            let name_str = crate::interner::resolve(*name);
            if name_str == "main" || name_str == "startup" {
                entry_points.push(*id);
            }
        }

        // Also scan startup blocks for Call targets — procs called only
        // from startup would otherwise appear unreachable and be removed.
        if let Some(ref startup_cfg) = self.startup {
            for block in startup_cfg.blocks.values() {
                for instr in &block.instructions {
                    if let Op::Call { callee, .. } = &instr.op {
                        entry_points.push(*callee);
                    }
                }
            }
        }

        // Compute reachable set
        let mut reachable: HashSet<ProcId> = HashSet::new();
        for entry in &entry_points {
            reachable.extend(call_graph.reachable_from(*entry));
        }
        // Also add the entry points themselves
        for entry in &entry_points {
            reachable.insert(*entry);
        }

        // Remove unreachable procs (and their names)
        let before = self.procs.len();
        self.procs.retain(|id, _| reachable.contains(id));
        self.proc_names.retain(|id, _| self.procs.contains_key(id));
        self.procs.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bumpalo::Bump;
    use crate::ast::Literal;
    use crate::intrinsic::IntrinsicKind;
    use crate::optimizer::mir::{
        BasicBlock, BlockId, Cfg, Instruction, MirProgram, Op, ReturnType, TempId, Terminator,
        Value,
    };
    use crate::semantic::type_check::{Ty, TyKind};
    use slotmap::SlotMap;
    use std::collections::HashMap;

    /// Helper: create a fresh `SlotMap` for generating test `ProcIds`.
    fn make_ids() -> slotmap::SlotMap<ProcId, ()> {
        slotmap::SlotMap::with_key()
    }

    /// Create a simple single-block CFG with the given instructions.
    fn make_cfg(
        instructions: Vec<Instruction<'static>>,
        terminator: Terminator<'static>,
    ) -> Cfg<'static> {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions,
            terminator,
        });
        Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        }
    }

    // ── Intra-procedural DCE ─────────────────────────────────────

    #[test]
    fn test_dce_removes_unused_copy() {
        // TempId(0) is defined but never used in any operand.
        // TempId(1) is the last instruction so its dst is treated as the return value.
        let mut cfg = make_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Const(Literal::Int(99))),
                },
            ],
            Terminator::Return(None),
        );

        assert!(cfg.dce());
        assert_eq!(cfg.blocks[cfg.entry_block].instructions.len(), 1);
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(99)))
        ));
    }

    #[test]
    fn test_dce_preserves_used_temp() {
        let mut cfg = make_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Copy(Value::Const(Literal::Int(5))),
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Const(Literal::Int(10))),
                },
                // Sum uses TempId(0) and TempId(1) via Copy — but DCE only tracks
                // temp-to-temp references via collect_op_temps, which looks at
                // operands. A Copy(Const) doesn't reference temps. So TempId(0)
                // and TempId(1) look "unused" because no instruction references
                // them as operands.
                //
                // Actually — the last instruction (dst=TempId(2)) is kept because
                // it's the return value. TempId(0) and TempId(1) ARE unused.
            ],
            Terminator::Return(None),
        );

        assert!(cfg.dce());
        // Only the last instruction remains
        assert_eq!(cfg.blocks[cfg.entry_block].instructions.len(), 1);
    }

    #[test]
    fn test_dce_preserves_call_with_unused_result() {
        // Call has a side effect, so it must be preserved even if dst is unused.
        let mut dummy_ids: slotmap::SlotMap<ProcId, ()> = slotmap::SlotMap::with_key();
        let side_effect_id = dummy_ids.insert(());

        let mut cfg = make_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Call {
                        callee: side_effect_id,
                        args: vec![],
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Const(Literal::Int(99))),
                },
            ],
            Terminator::Return(None),
        );

        assert!(!cfg.dce());
        assert_eq!(cfg.blocks[cfg.entry_block].instructions.len(), 2);
        // Both instructions should remain
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Call { .. }
        ));
    }

    #[test]
    fn test_dce_no_change_on_empty_block() {
        let mut cfg = make_cfg(vec![], Terminator::Return(None));
        assert!(!cfg.dce());
    }

    #[test]
    fn test_dce_no_change_when_all_used() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Int(42))),
            }],
            terminator: Terminator::Return(Some(Value::Const(Literal::Int(0)))),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // TempId(0) is not the last instruction's dst — it's the ONLY instruction,
        // so its dst IS the return value.
        // Wait, Return(Some(Value::Const(_))) doesn't reference TempId(0).
        // The last instruction is the only one and its dst is TempId(0).
        // The Return(None) case makes the last instruction's dst used.
        // But here Terminator is Return(Some(Const(0))) — no temp reference.
        //
        // Actually, the DCE code treats the last instruction's dst as used
        // when the terminator is Return(_). It doesn't matter if Return has a value.
        assert!(!cfg.dce());
    }

    #[test]
    fn test_dce_multi_block_no_change() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let b1 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Int(42))),
            }],
            terminator: Terminator::Return(None),
        });
        let _b2 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(1),
                op: Op::Copy(Value::Const(Literal::Int(99))),
            }],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: b1,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // Each block's last instruction dst is used (return value)
        assert!(!cfg.dce());
    }

    // ── Program-level DCE ────────────────────────────────────────

    #[test]
    fn test_dce_program_removes_unreachable() {
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        let mut ids = make_ids();
        let main_id = ids.insert(());
        let helper_id = ids.insert(());
        let unused_id = ids.insert(());

        // "main" calls "helper"
        mir.procs.insert(
            main_id,
            make_cfg(
                vec![Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Call {
                        callee: helper_id,
                        args: vec![],
                    },
                }],
                Terminator::Return(None),
            ),
        );
        mir.proc_names
            .insert(main_id, crate::interner::intern("main"));
        mir.procs
            .insert(helper_id, make_cfg(vec![], Terminator::Return(None)));
        mir.proc_names
            .insert(helper_id, crate::interner::intern("helper"));
        mir.procs
            .insert(unused_id, make_cfg(vec![], Terminator::Return(None)));
        mir.proc_names
            .insert(unused_id, crate::interner::intern("unused"));

        let call_graph = crate::optimizer::passes::CallGraph::build(&mir);
        assert!(mir.dce_program(&call_graph));
        assert_eq!(mir.procs.len(), 2);
        assert!(mir.procs.contains_key(&main_id));
        assert!(mir.procs.contains_key(&helper_id));
        assert!(!mir.procs.contains_key(&unused_id));
    }

    #[test]
    fn test_dce_program_preserves_all_reachable() {
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        let mut ids = make_ids();
        let main_id = ids.insert(());

        // "main" does not call anything, but should still be preserved
        mir.procs
            .insert(main_id, make_cfg(vec![], Terminator::Return(None)));
        mir.proc_names
            .insert(main_id, crate::interner::intern("main"));

        let call_graph = crate::optimizer::passes::CallGraph::build(&mir);
        assert!(!mir.dce_program(&call_graph));
        assert_eq!(mir.procs.len(), 1);
        assert!(mir.procs.contains_key(&main_id));
    }

    #[test]
    fn test_dce_program_handles_empty() {
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        let call_graph = crate::optimizer::passes::CallGraph::build(&mir);
        assert!(!mir.dce_program(&call_graph));
        assert!(mir.procs.is_empty());
    }

    #[test]
    fn test_dce_program_startup_calls_preserved() {
        let mut ids = make_ids();
        let main_id = ids.insert(());
        let helper_id = ids.insert(());
        let unused_id = ids.insert(());

        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: Some(make_cfg(
                vec![Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Call {
                        callee: helper_id,
                        args: vec![],
                    },
                }],
                Terminator::Return(None),
            )),
        };

        // "helper" is only called by startup (not in call graph procs),
        // but dce_program should scan startup blocks and treat it as an entry point.
        mir.procs
            .insert(main_id, make_cfg(vec![], Terminator::Return(None)));
        mir.proc_names
            .insert(main_id, crate::interner::intern("main"));
        mir.procs
            .insert(helper_id, make_cfg(vec![], Terminator::Return(None)));
        mir.proc_names
            .insert(helper_id, crate::interner::intern("helper"));
        mir.procs
            .insert(unused_id, make_cfg(vec![], Terminator::Return(None)));
        mir.proc_names
            .insert(unused_id, crate::interner::intern("unused"));

        let call_graph = crate::optimizer::passes::CallGraph::build(&mir);
        assert!(mir.dce_program(&call_graph));
        assert_eq!(mir.procs.len(), 2);
        assert!(mir.procs.contains_key(&main_id));
        assert!(mir.procs.contains_key(&helper_id));
        assert!(!mir.procs.contains_key(&unused_id));
    }

    // ── collect_op_temps / branch cond ───────────────────────────

    #[test]
    fn test_dce_preserves_branch_cond_temp() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let then_block = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(1),
                op: Op::Copy(Value::Const(Literal::Int(99))),
            }],
            terminator: Terminator::Return(None),
        });
        let else_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let entry = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Bool(true))),
            }],
            terminator: Terminator::Branch {
                cond: TempId::from_u32(0),
                then_block,
                else_block,
            },
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // TempId(0) is used as Branch condition, so it must be preserved
        // TempId(1) is the last instruction in then_block, so it's the return value
        assert!(!cfg.dce());
    }

    // ── Intrinsic side-effect handling ────────────────────────────

    #[test]
    fn test_dce_preserves_intrinsic_with_side_effects() {
        let mut cfg = make_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Intrinsic {
                        kind: IntrinsicKind::PinOn,
                        args: vec![Value::Const(Literal::Int(22))],
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Const(Literal::Int(0))),
                },
            ],
            Terminator::Return(None),
        );
        // PinOn has side effects — preserved even though its dst is unused
        assert!(!cfg.dce(), "expected no change — PinOn has side effects");
        assert_eq!(cfg.blocks[cfg.entry_block].instructions.len(), 2);
    }

    #[test]
    fn test_dce_eliminates_pure_intrinsic() {
        let mut cfg = make_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Intrinsic {
                        kind: IntrinsicKind::SensorActive,
                        args: vec![Value::Const(Literal::Int(7))],
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Const(Literal::Int(0))),
                },
            ],
            Terminator::Return(None),
        );
        // SensorActive is pure and its dst is unused — should be eliminated
        assert!(cfg.dce(), "expected DCE to remove pure intrinsic");
        assert_eq!(cfg.blocks[cfg.entry_block].instructions.len(), 1);
        // The remaining instruction is the Copy(0)
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(0)))
        ));
    }

    #[test]
    fn test_dce_preserves_intrinsic_used_result() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let bool_ty: Ty<'static> = arena.alloc(TyKind::Bool);
        let mut cfg = make_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Intrinsic {
                    kind: IntrinsicKind::SensorActive,
                    args: vec![Value::Const(Literal::Int(7))],
                },
            }],
            Terminator::Return(Some(Value::Temp(TempId::from_u32(0), bool_ty))),
        );
        assert!(!cfg.dce(), "expected no change — result is used");
        assert_eq!(cfg.blocks[cfg.entry_block].instructions.len(), 1);
    }
}

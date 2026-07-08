//! Inter-procedural optimization passes.

use crate::ast::Literal;
use crate::optimizer::mir::{Cfg, MirProgram, Op, Terminator, Value};
use crate::semantic::ir::ProcId;
use std::collections::HashMap;

impl MirProgram<'_> {
    /// Fold constants across procedure boundaries.
    /// Processes procs in topological order (leaves first) so that leaf proc
    /// constants are folded before their callers are analyzed.
    /// Returns a map of proc id → constant literal result (if the proc is
    /// a pure constant expression).
    #[must_use]
    pub fn fold_constants_ip(&self, topo_order: &[ProcId]) -> HashMap<ProcId, Option<Literal>> {
        let mut const_results: HashMap<ProcId, Option<Literal>> = HashMap::new();

        for proc_id in topo_order {
            // Skip procs that don't exist (shouldn't happen, but be safe)
            let Some(cfg) = self.procs.get(proc_id) else {
                continue;
            };

            // Check if the entry block ends with Return(Some(Const(lit)))
            let entry = &cfg.blocks[cfg.entry_block];
            let const_result = match &entry.terminator {
                Terminator::Return(Some(Value::Const(lit))) => Some(lit.clone()),
                _ => None,
            };

            const_results.insert(*proc_id, const_result);
        }

        const_results
    }
}

impl Cfg<'_> {
    /// Replace Call instructions where the callee is a known constant expression
    /// with a Copy(Const) of the result.
    pub(crate) fn inline_const_calls<S: ::std::hash::BuildHasher>(
        &mut self,
        const_results: &HashMap<ProcId, Option<Literal>, S>,
    ) -> bool {
        let mut changed = false;
        for block in self.blocks.values_mut() {
            for instr in &mut block.instructions {
                if let Op::Call { callee, .. }
                    | Op::Launch { callee, .. }
                    | Op::Fork { callee, .. }
                    | Op::Send { callee, .. } = &instr.op
                    && let Some(Some(result)) = const_results.get(callee)
                {
                    instr.op = Op::Copy(Value::Const(result.clone()));
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Literal;
    use crate::optimizer::mir::{
        BasicBlock, BlockId, Cfg, Instruction, MirProgram, Op, ReturnType, TempId, Terminator,
        Value,
    };
    use slotmap::SlotMap;
    use std::collections::HashMap;

    /// Create a single-block CFG.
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

    /// Helper: create a fresh `SlotMap` for generating test `ProcIds`.
    fn make_ids() -> slotmap::SlotMap<ProcId, ()> {
        slotmap::SlotMap::with_key()
    }

    // ── IP constant folding ──────────────────────────────────────

    #[test]
    fn test_fold_constants_ip_detects_constant_proc() {
        let mut ids = make_ids();
        let f_id = ids.insert(());
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        // Entry block returns a constant integer
        mir.procs.insert(
            f_id,
            make_cfg(
                vec![],
                Terminator::Return(Some(Value::Const(Literal::Int(42)))),
            ),
        );

        let order = vec![f_id];
        let results = mir.fold_constants_ip(&order);

        assert_eq!(results.len(), 1);
        assert!(matches!(results.get(&f_id), Some(Some(Literal::Int(42)))));
    }

    #[test]
    fn test_fold_constants_ip_detects_constant_bool() {
        let mut ids = make_ids();
        let ready_id = ids.insert(());
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        mir.procs.insert(
            ready_id,
            make_cfg(
                vec![],
                Terminator::Return(Some(Value::Const(Literal::Bool(true)))),
            ),
        );

        let order = vec![ready_id];
        let results = mir.fold_constants_ip(&order);

        assert!(matches!(
            results.get(&ready_id),
            Some(Some(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_constants_ip_non_constant_proc() {
        let mut ids = make_ids();
        let f_id = ids.insert(());
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        // Entry block returns None (no return value)
        mir.procs
            .insert(f_id, make_cfg(vec![], Terminator::Return(None)));

        let order = vec![f_id];
        let results = mir.fold_constants_ip(&order);

        assert_eq!(results.len(), 1);
        assert!(results.get(&f_id).unwrap().is_none());
    }

    #[test]
    fn test_fold_constants_ip_missing_proc_skipped() {
        let mut ids = make_ids();
        let nonexistent = ids.insert(());
        let mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        let order = vec![nonexistent];
        let results = mir.fold_constants_ip(&order);

        assert!(results.is_empty());
    }

    #[test]
    fn test_fold_constants_ip_multiple_procs() {
        let mut ids = make_ids();
        let a_id = ids.insert(());
        let b_id = ids.insert(());
        let c_id = ids.insert(());
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };
        mir.procs.insert(
            a_id,
            make_cfg(
                vec![],
                Terminator::Return(Some(Value::Const(Literal::Int(10)))),
            ),
        );
        mir.procs.insert(
            b_id,
            make_cfg(
                vec![],
                Terminator::Return(Some(Value::Const(Literal::Int(20)))),
            ),
        );
        mir.procs
            .insert(c_id, make_cfg(vec![], Terminator::Return(None)));

        let order = vec![a_id, b_id, c_id];
        let results = mir.fold_constants_ip(&order);

        assert_eq!(results.len(), 3);
        assert!(matches!(results.get(&a_id), Some(Some(Literal::Int(10)))));
        assert!(matches!(results.get(&b_id), Some(Some(Literal::Int(20)))));
        assert!(results.get(&c_id).unwrap().is_none());
    }

    // ── Inline constant calls ────────────────────────────────────

    #[test]
    fn test_inline_const_calls_replaces_call() {
        let mut dummy_ids: slotmap::SlotMap<ProcId, ()> = slotmap::SlotMap::with_key();
        let f_id = dummy_ids.insert(());

        let mut cfg = make_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Call {
                    callee: f_id,
                    args: vec![],
                },
            }],
            Terminator::Return(None),
        );

        let const_results = HashMap::from([(f_id, Some(Literal::Int(42)))]);

        assert!(cfg.inline_const_calls(&const_results));
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(42)))
        ));
    }

    #[test]
    fn test_inline_const_calls_no_match() {
        let mut dummy_ids: slotmap::SlotMap<ProcId, ()> = slotmap::SlotMap::with_key();
        let unknown_id = dummy_ids.insert(());

        let mut cfg = make_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Call {
                    callee: unknown_id,
                    args: vec![],
                },
            }],
            Terminator::Return(None),
        );

        let const_results = HashMap::new();

        assert!(!cfg.inline_const_calls(&const_results));
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Call { .. }
        ));
    }

    #[test]
    fn test_inline_const_calls_mixed_results() {
        let mut dummy_ids: slotmap::SlotMap<ProcId, ()> = slotmap::SlotMap::with_key();
        let const_proc_id = dummy_ids.insert(());
        let non_const_proc_id = dummy_ids.insert(());

        let mut cfg = make_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Call {
                        callee: const_proc_id,
                        args: vec![],
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Call {
                        callee: non_const_proc_id,
                        args: vec![],
                    },
                },
            ],
            Terminator::Return(None),
        );

        let const_results = HashMap::from([
            (const_proc_id, Some(Literal::Int(42))),
            (non_const_proc_id, None),
        ]);

        assert!(cfg.inline_const_calls(&const_results));
        let block = &cfg.blocks[cfg.entry_block];
        // const_proc call should be inlined
        assert!(matches!(
            &block.instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(42)))
        ));
        // non_const_proc call should remain as Call (None result)
        assert!(matches!(&block.instructions[1].op, Op::Call { .. }));
    }

    #[test]
    fn test_inline_const_calls_no_calls_in_cfg() {
        let mut dummy_ids: slotmap::SlotMap<ProcId, ()> = slotmap::SlotMap::with_key();
        let f_id = dummy_ids.insert(());
        let mut cfg = make_cfg(vec![], Terminator::Return(None));
        let const_results = HashMap::from([(f_id, Some(Literal::Int(42)))]);

        assert!(!cfg.inline_const_calls(&const_results));
    }
}

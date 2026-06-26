//! CFG simplification passes.

use crate::optimizer::mir::{BlockId, Cfg, Op, TempId, Terminator, Value};
use std::collections::HashMap;

impl Cfg<'_> {
    /// Eliminate branches where the condition is a constant Bool.
    /// Branch(true, then, else) → Jump(then), Branch(false, then, else) → Jump(else)
    ///
    /// # Panics
    /// Panics if a block ID in `terminators_to_update` is not present in `self.blocks`.
    pub(crate) fn eliminate_dead_branches(&mut self) -> bool {
        // First, collect all constant-defining instructions
        let mut const_values: HashMap<TempId, bool> = HashMap::new();
        for block in self.blocks.values() {
            for instr in &block.instructions {
                if let Op::Copy(Value::Const(crate::ast::Literal::Bool(v))) = &instr.op {
                    const_values.insert(instr.dst, *v);
                }
            }
        }

        let mut changed = false;
        let mut terminators_to_update: Vec<(BlockId, Terminator)> = Vec::new();

        for (block_id, block) in &self.blocks {
            if let Terminator::Branch {
                cond,
                then_block,
                else_block,
            } = &block.terminator
                && let Some(val) = const_values.get(cond)
            {
                let new_term = if *val {
                    Terminator::Jump(*then_block)
                } else {
                    Terminator::Jump(*else_block)
                };
                terminators_to_update.push((block_id, new_term));
            }
        }

        for (block_id, terminator) in terminators_to_update {
            self.blocks.get_mut(block_id).unwrap().terminator = terminator;
            changed = true;
        }

        changed
    }
}

impl Cfg<'_> {
    /// Collapse jump chains: if block A ends with Jump(B) and B has only one
    /// predecessor, merge B's instructions into A and adopt B's terminator.
    ///
    /// # Panics
    /// Panics if a block ID referenced as a jump target is not found in
    /// `self.blocks`.
    pub(crate) fn collapse_jump_chains(&mut self) -> bool {
        // Compute predecessor counts
        let mut pred_count: HashMap<BlockId, usize> = HashMap::new();
        for block in self.blocks.values() {
            match &block.terminator {
                Terminator::Jump(target) => {
                    *pred_count.entry(*target).or_insert(0) += 1;
                }
                Terminator::Branch {
                    then_block,
                    else_block,
                    ..
                } => {
                    *pred_count.entry(*then_block).or_insert(0) += 1;
                    *pred_count.entry(*else_block).or_insert(0) += 1;
                }
                Terminator::Return(_) => {}
            }
        }

        let mut changed = false;
        let mut blocks_to_remove: Vec<(BlockId, BlockId)> = Vec::new(); // (source, target) where source jumps to target

        for (block_id, block) in &self.blocks {
            if let Terminator::Jump(target) = &block.terminator {
                // Only collapse if target has exactly one predecessor (this block)
                if pred_count.get(target) == Some(&1) && block_id != *target {
                    blocks_to_remove.push((block_id, *target));
                }
            }
        }

        for (source, target) in &blocks_to_remove {
            // Skip if target or source block was already removed by a previous iteration
            if !self.blocks.contains_key(*target) || !self.blocks.contains_key(*source) {
                continue;
            }
            // Merge target's instructions into source
            let target_instructions = {
                let target_block = self.blocks.get(*target).unwrap();
                target_block.instructions.clone()
            };
            let target_terminator = {
                let target_block = self.blocks.get(*target).unwrap();
                target_block.terminator.clone()
            };

            let source_block = self.blocks.get_mut(*source).unwrap();
            source_block.instructions.extend(target_instructions);
            source_block.terminator = target_terminator;

            // Remove the target block
            self.blocks.remove(*target);
            changed = true;
        }

        changed
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::Literal;
    use crate::optimizer::mir::{
        BasicBlock, BlockId, Cfg, Instruction, Op, ReturnType, TempId, Terminator, Value,
    };
    use slotmap::SlotMap;

    /// Create a CFG with a single entry block and no instructions.
    fn simple_cfg(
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

    // ── Dead branch elimination ──────────────────────────────────

    #[test]
    fn test_eliminate_branch_true() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let else_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let then_block = blocks.insert(BasicBlock {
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

        assert!(cfg.eliminate_dead_branches());
        assert!(matches!(
            cfg.blocks[entry].terminator,
            Terminator::Jump(b) if b == then_block
        ));
    }

    #[test]
    fn test_eliminate_branch_false() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let else_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let then_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let entry = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Bool(false))),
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

        assert!(cfg.eliminate_dead_branches());
        assert!(matches!(
            cfg.blocks[entry].terminator,
            Terminator::Jump(b) if b == else_block
        ));
    }

    #[test]
    fn test_eliminate_branch_non_const_cond() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let else_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let then_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let entry = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Branch {
                cond: TempId::from_u32(99), // not defined by any instruction
                then_block,
                else_block,
            },
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        assert!(!cfg.eliminate_dead_branches());
        // Still a Branch
        assert!(matches!(
            cfg.blocks[entry].terminator,
            Terminator::Branch { .. }
        ));
    }

    #[test]
    fn test_eliminate_branch_const_in_different_block() {
        // The condition temp is defined in a different block from the Branch
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let def_block = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Bool(true))),
            }],
            terminator: Terminator::Return(None),
        });
        let then_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let else_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let branch_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Branch {
                cond: TempId::from_u32(0),
                then_block,
                else_block,
            },
        });
        let mut cfg = Cfg {
            entry_block: def_block,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // eliminate_dead_branches scans ALL blocks for const-defining instructions
        assert!(cfg.eliminate_dead_branches());
        assert!(matches!(
            cfg.blocks[branch_block].terminator,
            Terminator::Jump(b) if b == then_block
        ));
    }

    // ── Jump chain collapsing ────────────────────────────────────

    #[test]
    fn test_collapse_simple_jump_chain() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let target = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Int(42))),
            }],
            terminator: Terminator::Return(None),
        });
        let entry = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Jump(target),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        assert!(cfg.collapse_jump_chains());

        // Entry block should now have the target's instructions and terminator
        let block = &cfg.blocks[entry];
        assert_eq!(block.instructions.len(), 1);
        assert!(matches!(
            &block.instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(42)))
        ));
        assert!(matches!(block.terminator, Terminator::Return(None)));

        // Target block should be removed
        assert!(!cfg.blocks.contains_key(target));
    }

    #[test]
    fn test_collapse_no_multi_predecessor() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let target = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let a = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Jump(target),
        });
        let _b = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Jump(target),
        });
        // target now has 2 predecessors (a and _b)
        let mut cfg = Cfg {
            entry_block: a,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        assert!(!cfg.collapse_jump_chains());
        // Target block should still exist
        assert!(cfg.blocks.contains_key(target));
    }

    #[test]
    fn test_collapse_jump_chain_chain() {
        // A -> B -> C. collapse_jump_chains processes both (B, C) and (A, B)
        // in a single pass: B absorbs C, then A absorbs B (with C's terminator).
        // After one pass, A has C's terminator and B+C's instructions.
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let c = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let b = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Copy(Value::Const(Literal::Int(7))),
            }],
            terminator: Terminator::Jump(c),
        });
        let a = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Jump(b),
        });
        let mut cfg = Cfg {
            entry_block: a,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // Single pass fully collapses A -> B -> C
        assert!(cfg.collapse_jump_chains());
        assert!(!cfg.blocks.contains_key(b), "B should be removed");
        assert!(!cfg.blocks.contains_key(c), "C should be removed");

        // A now has B's instructions and C's terminator (Return)
        let block_a = &cfg.blocks[a];
        assert_eq!(block_a.instructions.len(), 1);
        assert!(matches!(block_a.terminator, Terminator::Return(None)));

        // Subsequent call has no effect
        assert!(!cfg.collapse_jump_chains());
    }

    // ── No-change / returning false ──────────────────────────────

    #[test]
    fn test_eliminate_no_branches() {
        let mut cfg = simple_cfg(vec![], Terminator::Return(None));
        assert!(!cfg.eliminate_dead_branches());
    }

    #[test]
    fn test_collapse_no_jumps() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };
        assert!(!cfg.collapse_jump_chains());
    }
}

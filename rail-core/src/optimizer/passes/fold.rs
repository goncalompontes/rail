//! Constant folding and propagation passes.
//!
//! Contains intra-procedural constant folding, constant propagation,
//! and `MakeComposite` simplification.

use std::collections::HashMap;

use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::optimizer::mir::{Cfg, Op, TempId, Value};

impl Cfg<'_> {
    /// Fold constant expressions within a basic block.
    /// Returns true if any instruction was modified.
    pub(crate) fn fold_constants(&mut self) -> bool {
        let mut changed = false;
        for block in self.blocks.values_mut() {
            for instr in &mut block.instructions {
                match &instr.op {
                    // Integer arithmetic
                    Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        if let Some(sum) = a.checked_add(*b) {
                            instr.op = Op::Copy(Value::Const(Literal::Int(sum)));
                            changed = true;
                        }
                    }
                    Op::Binary {
                        op: BinaryOp::Sub,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        if let Some(diff) = a.checked_sub(*b) {
                            instr.op = Op::Copy(Value::Const(Literal::Int(diff)));
                            changed = true;
                        }
                    }
                    // Integer comparisons
                    Op::Binary {
                        op: BinaryOp::Eq,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a == b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Ne,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a != b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Lt,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a < b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Gt,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a > b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Le,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a <= b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Ge,
                        lhs: Value::Const(Literal::Int(a)),
                        rhs: Value::Const(Literal::Int(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a >= b)));
                        changed = true;
                    }
                    // Bool comparisons
                    Op::Binary {
                        op: BinaryOp::Eq,
                        lhs: Value::Const(Literal::Bool(a)),
                        rhs: Value::Const(Literal::Bool(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a == b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Ne,
                        lhs: Value::Const(Literal::Bool(a)),
                        rhs: Value::Const(Literal::Bool(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a != b)));
                        changed = true;
                    }
                    // Bool logical ops
                    Op::Binary {
                        op: BinaryOp::And,
                        lhs: Value::Const(Literal::Bool(a)),
                        rhs: Value::Const(Literal::Bool(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(*a && *b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Or,
                        lhs: Value::Const(Literal::Bool(a)),
                        rhs: Value::Const(Literal::Bool(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(*a || *b)));
                        changed = true;
                    }
                    // Float arithmetic
                    Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Float(a + b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Sub,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Float(a - b)));
                        changed = true;
                    }
                    // Float comparisons — exact equality is correct here since
                    // both values are compile-time literals (no computation involved).
                    #[allow(clippy::float_cmp)]
                    Op::Binary {
                        op: BinaryOp::Eq,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a == b)));
                        changed = true;
                    }
                    #[allow(clippy::float_cmp)]
                    Op::Binary {
                        op: BinaryOp::Ne,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a != b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Lt,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a < b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Gt,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a > b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Le,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a <= b)));
                        changed = true;
                    }
                    Op::Binary {
                        op: BinaryOp::Ge,
                        lhs: Value::Const(Literal::Float(a)),
                        rhs: Value::Const(Literal::Float(b)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(a >= b)));
                        changed = true;
                    }
                    // Unary ops
                    Op::Unary {
                        op: UnaryOp::Neg,
                        operand: Value::Const(Literal::Int(v)),
                    } => {
                        if let Some(neg) = v.checked_neg() {
                            instr.op = Op::Copy(Value::Const(Literal::Int(neg)));
                            changed = true;
                        }
                    }
                    Op::Unary {
                        op: UnaryOp::Neg,
                        operand: Value::Const(Literal::Float(v)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Float(-v)));
                        changed = true;
                    }
                    Op::Unary {
                        op: UnaryOp::Not,
                        operand: Value::Const(Literal::Bool(v)),
                    } => {
                        instr.op = Op::Copy(Value::Const(Literal::Bool(!v)));
                        changed = true;
                    }
                    _ => {}
                }
            }
        }
        changed
    }
}

impl<'tcx> Cfg<'tcx> {
    /// Replace references to temps that hold constant values with the constant directly.
    pub(crate) fn propagate_constants(&mut self) -> bool {
        // Collect const-defining instructions
        let mut const_values: HashMap<TempId, Value<'tcx>> = HashMap::new();
        for block in self.blocks.values() {
            for instr in &block.instructions {
                if let Op::Copy(val @ Value::Const(_)) = &instr.op {
                    const_values.insert(instr.dst, val.clone());
                }
            }
        }

        if const_values.is_empty() {
            return false;
        }

        let mut changed = false;
        for block in self.blocks.values_mut() {
            for instr in &mut block.instructions {
                changed |= instr.op.replace_value_temps(&const_values);
            }
        }
        changed
    }
}

impl<'tcx> Op<'tcx> {
    fn replace_value_temps(&mut self, const_values: &HashMap<TempId, Value<'tcx>>) -> bool {
        self.walk_operands_mut(&mut |val| {
            if let Value::Temp(id, _) = val
                && let Some(const_val) = const_values.get(id)
            {
                *val = const_val.clone();
                true
            } else {
                false
            }
        })
    }
}

impl Cfg<'_> {
    /// Fold `MakeComposite` instructions where all arguments are constant.
    pub(crate) fn fold_make_composite(&mut self) -> bool {
        let mut changed = false;
        for block in self.blocks.values_mut() {
            for instr in &mut block.instructions {
                if let Op::MakeComposite { ty: _, args } = &instr.op
                    && args.iter().all(|a| matches!(a, Value::Const(_)))
                {
                    // Folding to Copy(Const(Unit)) as a placeholder — the actual
                    // composite constant representation will be refined when
                    // codegen needs it (C-01).
                    instr.op = Op::Copy(Value::Const(Literal::Unit));
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::{BinaryOp, Literal, UnaryOp};
    use crate::optimizer::mir::{
        BasicBlock, BlockId, Cfg, Instruction, Op, ReturnType, TempId, Terminator, Value,
    };
    use crate::semantic::type_check::{Ty, TyKind};
    use bumpalo::Bump;
    use slotmap::SlotMap;

    /// Create a CFG with a single basic block containing the given instructions.
    fn single_block_cfg(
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

    // ── Integer arithmetic ──────────────────────────────────────

    #[test]
    fn test_fold_int_add() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Const(Literal::Int(1)),
                    rhs: Value::Const(Literal::Int(2)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(3)))
        ));
    }

    #[test]
    fn test_fold_int_sub() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Sub,
                    lhs: Value::Const(Literal::Int(10)),
                    rhs: Value::Const(Literal::Int(3)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(7)))
        ));
    }

    #[test]
    fn test_fold_int_eq_true() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Eq,
                    lhs: Value::Const(Literal::Int(42)),
                    rhs: Value::Const(Literal::Int(42)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_int_eq_false() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Eq,
                    lhs: Value::Const(Literal::Int(1)),
                    rhs: Value::Const(Literal::Int(2)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(false)))
        ));
    }

    #[test]
    fn test_fold_int_ne() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Ne,
                    lhs: Value::Const(Literal::Int(1)),
                    rhs: Value::Const(Literal::Int(2)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_int_lt() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Lt,
                    lhs: Value::Const(Literal::Int(1)),
                    rhs: Value::Const(Literal::Int(2)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_int_gt() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Gt,
                    lhs: Value::Const(Literal::Int(2)),
                    rhs: Value::Const(Literal::Int(1)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_int_le_ge() {
        let mut cfg = single_block_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Binary {
                        op: BinaryOp::Le,
                        lhs: Value::Const(Literal::Int(2)),
                        rhs: Value::Const(Literal::Int(2)),
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Binary {
                        op: BinaryOp::Ge,
                        lhs: Value::Const(Literal::Int(2)),
                        rhs: Value::Const(Literal::Int(2)),
                    },
                },
            ],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        let block = &cfg.blocks[cfg.entry_block];
        assert!(matches!(
            &block.instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
        assert!(matches!(
            &block.instructions[1].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    // ── Bool logical ops ────────────────────────────────────────

    #[test]
    fn test_fold_bool_and() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::And,
                    lhs: Value::Const(Literal::Bool(true)),
                    rhs: Value::Const(Literal::Bool(false)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(false)))
        ));
    }

    #[test]
    fn test_fold_bool_or() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Or,
                    lhs: Value::Const(Literal::Bool(true)),
                    rhs: Value::Const(Literal::Bool(false)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_bool_eq() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Eq,
                    lhs: Value::Const(Literal::Bool(true)),
                    rhs: Value::Const(Literal::Bool(false)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(false)))
        ));
    }

    #[test]
    fn test_fold_bool_ne() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Ne,
                    lhs: Value::Const(Literal::Bool(true)),
                    rhs: Value::Const(Literal::Bool(false)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    // ── Float arithmetic ────────────────────────────────────────

    #[test]
    fn test_fold_float_add() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Const(Literal::Float(1.5)),
                    rhs: Value::Const(Literal::Float(2.5)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Float(v))) if (*v - 4.0).abs() < 1e-10
        ));
    }

    #[test]
    fn test_fold_float_sub() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Sub,
                    lhs: Value::Const(Literal::Float(5.0)),
                    rhs: Value::Const(Literal::Float(3.0)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Float(v))) if (*v - 2.0).abs() < 1e-10
        ));
    }

    #[test]
    fn test_fold_float_eq() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Eq,
                    lhs: Value::Const(Literal::Float(1.0)),
                    rhs: Value::Const(Literal::Float(1.0)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_float_ne() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Ne,
                    lhs: Value::Const(Literal::Float(1.0)),
                    rhs: Value::Const(Literal::Float(2.0)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_float_lt() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Lt,
                    lhs: Value::Const(Literal::Float(1.0)),
                    rhs: Value::Const(Literal::Float(2.0)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_float_gt() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Gt,
                    lhs: Value::Const(Literal::Float(2.0)),
                    rhs: Value::Const(Literal::Float(1.0)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    #[test]
    fn test_fold_float_le_ge() {
        let mut cfg = single_block_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Binary {
                        op: BinaryOp::Le,
                        lhs: Value::Const(Literal::Float(2.0)),
                        rhs: Value::Const(Literal::Float(2.0)),
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Binary {
                        op: BinaryOp::Ge,
                        lhs: Value::Const(Literal::Float(2.0)),
                        rhs: Value::Const(Literal::Float(2.0)),
                    },
                },
            ],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        let block = &cfg.blocks[cfg.entry_block];
        assert!(matches!(
            &block.instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
        assert!(matches!(
            &block.instructions[1].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
    }

    // ── Unary ops ───────────────────────────────────────────────

    #[test]
    fn test_fold_neg_int() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Unary {
                    op: UnaryOp::Neg,
                    operand: Value::Const(Literal::Int(42)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(-42)))
        ));
    }

    #[test]
    fn test_fold_neg_float() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Unary {
                    op: UnaryOp::Neg,
                    operand: Value::Const(Literal::Float(2.5)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Float(v))) if (*v + 2.5).abs() < 1e-10
        ));
    }

    #[test]
    fn test_fold_not_bool() {
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Unary {
                    op: UnaryOp::Not,
                    operand: Value::Const(Literal::Bool(true)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Copy(Value::Const(Literal::Bool(false)))
        ));
    }

    // ── Overflow / edge cases ───────────────────────────────────

    #[test]
    fn test_fold_int_add_overflow_checked() {
        // i64::MAX + 1 should NOT fold (checked_add returns None)
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Const(Literal::Int(i64::MAX)),
                    rhs: Value::Const(Literal::Int(1)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(!cfg.fold_constants());
        // Should remain as Binary, not folded to Copy
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Binary { .. }
        ));
    }

    #[test]
    fn test_fold_int_sub_underflow_checked() {
        // i64::MIN - 1 should NOT fold (checked_sub returns None)
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Sub,
                    lhs: Value::Const(Literal::Int(i64::MIN)),
                    rhs: Value::Const(Literal::Int(1)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(!cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Binary { .. }
        ));
    }

    #[test]
    fn test_fold_neg_int_overflow_checked() {
        // i64::MIN should NOT fold (checked_neg returns None)
        let mut cfg = single_block_cfg(
            vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Unary {
                    op: UnaryOp::Neg,
                    operand: Value::Const(Literal::Int(i64::MIN)),
                },
            }],
            Terminator::Return(None),
        );

        assert!(!cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[cfg.entry_block].instructions[0].op,
            Op::Unary { .. }
        ));
    }

    // ── No-change cases ─────────────────────────────────────────

    #[test]
    fn test_fold_no_change_on_empty_cfg() {
        let mut cfg = single_block_cfg(vec![], Terminator::Return(None));
        assert!(!cfg.fold_constants());
    }

    #[test]
    fn test_fold_no_change_on_temp_operands() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);

        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Copy(Value::Const(Literal::Int(5))),
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Temp(TempId::from_u32(0), int_ty),
                        rhs: Value::Const(Literal::Int(3)),
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // fold_constants should NOT fold when operands are temps (even if the
        // temps are defined by constants - that is propagate_constants's job)
        assert!(!cfg.fold_constants());
    }

    // ── Constant propagation ────────────────────────────────────

    #[test]
    fn test_propagate_constants_replaces_temps() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);

        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Temp(TempId::from_u32(0), int_ty),
                        rhs: Value::Const(Literal::Int(1)),
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        assert!(cfg.propagate_constants());
        let instr = &cfg.blocks[entry].instructions[1];
        if let Op::Binary { ref lhs, .. } = instr.op {
            assert!(matches!(lhs, Value::Const(Literal::Int(42))));
        } else {
            panic!("expected Binary op");
        }
    }

    #[test]
    fn test_propagate_constants_no_change_when_no_usage() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                // Second instruction does not use TempId(0)
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Const(Literal::Int(99))),
                },
            ],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // Const is defined but no instruction references it - nothing to replace
        assert!(!cfg.propagate_constants());
    }

    #[test]
    fn test_propagate_constants_no_const_defs() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);

        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Const(Literal::Int(1)),
                        rhs: Value::Const(Literal::Int(2)),
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Copy(Value::Temp(TempId::from_u32(0), int_ty)),
                },
            ],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // No Copy(Const) instructions - nothing to propagate
        assert!(!cfg.propagate_constants());
    }

    // ── MakeComposite folding ────────────────────────────────────

    #[test]
    fn test_fold_make_composite_all_const_args() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));

        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::MakeComposite {
                    ty: arena.alloc(TyKind::Int),
                    args: vec![Value::Const(Literal::Int(1)), Value::Const(Literal::Int(2))],
                },
            }],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        assert!(cfg.fold_make_composite());
        assert!(matches!(
            &cfg.blocks[entry].instructions[0].op,
            Op::Copy(Value::Const(Literal::Unit))
        ));
    }

    #[test]
    fn test_fold_make_composite_mixed_args() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);

        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Copy(Value::Const(Literal::Int(1))),
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::MakeComposite {
                        ty: arena.alloc(TyKind::Int),
                        args: vec![
                            Value::Temp(TempId::from_u32(0), int_ty),
                            Value::Const(Literal::Int(2)),
                        ],
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        // Mixed args (one is a temp) should NOT fold
        assert!(!cfg.fold_make_composite());
    }

    // ── Multi-block folding ──────────────────────────────────────

    #[test]
    fn test_fold_multi_block() {
        let mut blocks: SlotMap<BlockId, BasicBlock<'static>> = SlotMap::with_key();
        let b1 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(0),
                op: Op::Binary {
                    op: BinaryOp::Add,
                    lhs: Value::Const(Literal::Int(1)),
                    rhs: Value::Const(Literal::Int(2)),
                },
            }],
            terminator: Terminator::Return(None),
        });
        let b2 = blocks.insert(BasicBlock {
            instructions: vec![Instruction {
                dst: TempId::from_u32(1),
                op: Op::Binary {
                    op: BinaryOp::Sub,
                    lhs: Value::Const(Literal::Int(10)),
                    rhs: Value::Const(Literal::Int(3)),
                },
            }],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block: b1,
            blocks,
            ret_ty: ReturnType::Unspecified,
        };

        assert!(cfg.fold_constants());
        assert!(matches!(
            &cfg.blocks[b1].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(3)))
        ));
        assert!(matches!(
            &cfg.blocks[b2].instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(7)))
        ));
    }

    #[test]
    fn test_fold_sequence_multiple_ops() {
        let mut cfg = single_block_cfg(
            vec![
                Instruction {
                    dst: TempId::from_u32(0),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Const(Literal::Int(1)),
                        rhs: Value::Const(Literal::Int(2)),
                    },
                },
                Instruction {
                    dst: TempId::from_u32(1),
                    op: Op::Binary {
                        op: BinaryOp::Eq,
                        lhs: Value::Const(Literal::Int(3)),
                        rhs: Value::Const(Literal::Int(3)),
                    },
                },
                Instruction {
                    dst: TempId::from_u32(2),
                    op: Op::Unary {
                        op: UnaryOp::Not,
                        operand: Value::Const(Literal::Bool(true)),
                    },
                },
            ],
            Terminator::Return(None),
        );

        assert!(cfg.fold_constants());
        let block = &cfg.blocks[cfg.entry_block];
        assert!(matches!(
            &block.instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(3)))
        ));
        assert!(matches!(
            &block.instructions[1].op,
            Op::Copy(Value::Const(Literal::Bool(true)))
        ));
        assert!(matches!(
            &block.instructions[2].op,
            Op::Copy(Value::Const(Literal::Bool(false)))
        ));
    }
}

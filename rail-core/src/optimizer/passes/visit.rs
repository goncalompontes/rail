//! MIR traversal utilities for optimization passes.
//!
//! Provides reusable visitor functions for walking MIR structures
//! (Ops, Values, Instructions, Blocks). These consolidate the
//! duplicated Op-variant pattern-matching that previously existed
//! across multiple pass files.

use crate::optimizer::mir::{Cfg, Op, Value};

/// Walk all value operands in an `Op` mutably, calling `f` for each.
///
/// If `f` returns `true`, sets a `changed` flag. Returns `true` if
/// any call to `f` returned `true`.
pub fn walk_op_operands_mut<'tcx>(
    op: &mut Op<'tcx>,
    f: &mut impl FnMut(&mut Value<'tcx>) -> bool,
) -> bool {
    let mut changed = false;
    match op {
        Op::Binary { lhs, rhs, .. } => {
            changed |= f(lhs);
            changed |= f(rhs);
        }
        Op::Unary { operand, .. } => changed |= f(operand),
        Op::Copy(val) => changed |= f(val),
        Op::Call { args, .. } | Op::MakeComposite { args, .. } => {
            for arg in args.iter_mut() {
                changed |= f(arg);
            }
        }
        Op::MethodCall { receiver, args, .. } => {
            changed |= f(receiver);
            for arg in args.iter_mut() {
                changed |= f(arg);
            }
        }
        Op::Field { receiver, .. } => changed |= f(receiver),
    }
    changed
}

/// Walk all value operands in an `Op` (read-only), calling `f` for each.
pub fn walk_op_operands<'tcx>(op: &Op<'tcx>, f: &mut impl FnMut(&Value<'tcx>)) {
    match op {
        Op::Binary { lhs, rhs, .. } => {
            f(lhs);
            f(rhs);
        }
        Op::Unary { operand, .. } => f(operand),
        Op::Copy(val) => f(val),
        Op::Call { args, .. } | Op::MakeComposite { args, .. } => {
            for arg in args {
                f(arg);
            }
        }
        Op::MethodCall { receiver, args, .. } => {
            f(receiver);
            for arg in args {
                f(arg);
            }
        }
        Op::Field { receiver, .. } => f(receiver),
    }
}

/// Iterate mutably over all instructions across all blocks in a `Cfg`.
pub fn each_instr_mut<'tcx>(
    cfg: &mut Cfg<'tcx>,
    f: &mut impl FnMut(&mut crate::optimizer::mir::Instruction<'tcx>),
) {
    for block in cfg.blocks.values_mut() {
        for instr in &mut block.instructions {
            f(instr);
        }
    }
}

/// Iterate over all instructions across all blocks in a `Cfg` (read-only).
pub fn each_instr<'tcx>(
    cfg: &Cfg<'tcx>,
    f: &mut impl FnMut(&crate::optimizer::mir::Instruction<'tcx>),
) {
    for block in cfg.blocks.values() {
        for instr in &block.instructions {
            f(instr);
        }
    }
}

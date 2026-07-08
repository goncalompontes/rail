//! MIR traversal utilities for optimization passes.
//!
//! Provides reusable visitor functions for walking MIR structures
//! (Ops, Values, Instructions, Blocks). These consolidate the
//! duplicated Op-variant pattern-matching that previously existed
//! across multiple pass files.

use crate::optimizer::mir::{Cfg, Instruction, Op, Value};

impl<'tcx> Op<'tcx> {
    /// Walk all value operands mutably, calling `f` for each.
    ///
    /// If `f` returns `true`, sets a `changed` flag. Returns `true` if
    /// any call to `f` returned `true`.
    pub fn walk_operands_mut(&mut self, f: &mut impl FnMut(&mut Value<'tcx>) -> bool) -> bool {
        let mut changed = false;
        match self {
            Op::Binary { lhs, rhs, .. } => {
                changed |= f(lhs);
                changed |= f(rhs);
            }
            Op::Unary { operand, .. } => changed |= f(operand),
            Op::Copy(val) => changed |= f(val),
            Op::Call { args, .. }
            | Op::Launch { args, .. }
            | Op::Fork { args, .. }
            | Op::MakeComposite { args, .. }
            | Op::IntrinsicCall { args, .. } => {
                for arg in args.iter_mut() {
                    changed |= f(arg);
                }
            }
            Op::Send { loco, args, .. } => {
                changed |= f(loco);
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

    /// Walk all value operands (read-only), calling `f` for each.
    pub fn walk_operands(&self, f: &mut impl FnMut(&Value<'tcx>)) {
        match self {
            Op::Binary { lhs, rhs, .. } => {
                f(lhs);
                f(rhs);
            }
            Op::Unary { operand, .. } => f(operand),
            Op::Copy(val) => f(val),
            Op::Call { args, .. }
            | Op::Launch { args, .. }
            | Op::Fork { args, .. }
            | Op::MakeComposite { args, .. }
            | Op::IntrinsicCall { args, .. } => {
                for arg in args {
                    f(arg);
                }
            }
            Op::Send { loco, args, .. } => {
                f(loco);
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
}

impl Cfg<'_> {
    /// Iterate mutably over all instructions across all blocks.
    pub fn each_instr_mut(&mut self, f: &mut impl FnMut(&mut Instruction<'_>)) {
        for block in self.blocks.values_mut() {
            for instr in &mut block.instructions {
                f(instr);
            }
        }
    }

    /// Iterate over all instructions across all blocks (read-only).
    pub fn each_instr(&self, f: &mut impl FnMut(&Instruction<'_>)) {
        for block in self.blocks.values() {
            for instr in &block.instructions {
                f(instr);
            }
        }
    }
}

//! Shared block/statement traversal, factored out of `const_fold`,
//! `specialize`, and `dce`'s near-identical hand-rolled walkers — each of
//! those repeated the same `match stmt { Expr | Block | Binding | Launch
//! | Fork | Send }` recursion shape, only their per-leaf logic differed,
//! and three of them (all of `specialize`'s) never visited the block's
//! own terminator at all — an inconsistency fixed here by construction.
//!
//! `dce`'s walker isn't built on this: it needs reverse-order traversal
//! and a per-statement removal decision that doesn't fit this shape.

use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::semantic::ir::program::{HirBlock, HirExpr, HirStmt, HirTerminator};

/// One thing `walk_block`/`walk_block_mut` can hand to its callback: a
/// non-`Block` statement, or the block's own tail expression. Kept as one
/// enum (rather than two separate callbacks) so callers can close over
/// the same mutable state for both without a double-borrow conflict.
pub(super) enum WalkItem<S> {
    Stmt(S),
    Terminator(Id<HirExpr>),
}

pub(super) fn walk_block(
    block: &HirBlock,
    f: &mut impl FnMut(&IdVec<HirExpr>, WalkItem<&HirStmt>),
) {
    for stmt in &block.stmts {
        if let HirStmt::Block(inner) = stmt {
            walk_block(inner, f);
        } else {
            f(&block.exprs, WalkItem::Stmt(stmt));
        }
    }
    if let HirTerminator::Expr(id) = block.terminator {
        f(&block.exprs, WalkItem::Terminator(id));
    }
}

pub(super) fn walk_block_mut(
    block: &mut HirBlock,
    f: &mut impl FnMut(&mut IdVec<HirExpr>, WalkItem<&mut HirStmt>),
) {
    for stmt in &mut block.stmts {
        if let HirStmt::Block(inner) = stmt {
            walk_block_mut(inner, f);
        } else {
            f(&mut block.exprs, WalkItem::Stmt(stmt));
        }
    }
    if let HirTerminator::Expr(id) = block.terminator {
        f(&mut block.exprs, WalkItem::Terminator(id));
    }
}

//! Constant folding pass for the HIR.
//!
//! Folds compile-time constant expressions into their results using
//! the "external visitation" pattern from
//! <https://blog.jsbarretto.com/post/better-visitors>.
//!
//! Each expression's children are folded first (via `HirExpr::for_children_mut`),
//! then the expression itself is inspected for foldable patterns. This
//! bottom-up approach ensures that when we inspect a `Binary(Add, lhs, rhs)`,
//! both `lhs` and `rhs` have already been folded to literal values if
//! possible.
//!
//! # Foldable operations
//!
//! | Pattern | Result |
//! |---------|--------|
//! | `Int + Int` | `Int` |
//! | `Int - Int` | `Int` |
//! | `Int == Int` | `Bool` |
//! | `Int != Int` | `Bool` |
//! | `Int < Int`  | `Bool` |
//! | `Int > Int`  | `Bool` |
//! | `Int <= Int` | `Bool` |
//! | `Int >= Int` | `Bool` |
//! | `Float + Float` | `Float` |
//! | `Float - Float` | `Float` |
//! | `Float == Float` | `Bool` |
//! | `Float != Float` | `Bool` |
//! | `Float < Float`  | `Bool` |
//! | `Float > Float`  | `Bool` |
//! | `Float <= Float` | `Bool` |
//! | `Float >= Float` | `Bool` |
//! | `Bool && Bool` | `Bool` |
//! | `Bool \|\| Bool` | `Bool` |
//! | `Bool == Bool` | `Bool` |
//! | `Bool != Bool` | `Bool` |
//! | `- Int` | `Int` |
//! | `- Float` | `Float` |
//! | `! Bool` | `Bool` |

use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::recode::hir::{HirExpr, HirExprKind, HirProgram, HirStmt, ProcHir, Value};
use crate::recode::id_vec::{Id, IdVec};
use crate::recode::ty::Ty;

// ── Entry point ───────────────────────────────────────────

/// Run constant folding on every procedure body in the program.
///
/// Transforms `HirProgram` in place. Idempotent — safe to call multiple
/// times (second pass finds nothing to fold).
pub fn const_fold(program: &mut HirProgram) {
    for phir in program.proc_bodies.iter_mut() {
        const_fold_proc(phir);
    }
}

/// Run constant folding on a single procedure's HIR.
pub fn const_fold_proc(phir: &mut ProcHir) {
    // Collect the top-level expression IDs from the body, then fold each
    // subtree. We do this instead of iterating the entire pool so that
    // orphan expressions (allocated but unreferenced) are skipped.
    let roots = body_expr_ids(&phir.body.stmts);
    for id in roots {
        const_fold_expr(&mut phir.exprs, id);
    }
}

// ── Expression-level folding ──────────────────────────────

/// Recursively fold constant sub-expressions under `id`, then fold `id`
/// itself if it becomes a constant expression.
///
/// This is the core of the "external visitation" pattern: we control the
/// recursion explicitly by calling `for_children_mut` first, then applying
/// our folding logic afterwards.
fn const_fold_expr(exprs: &mut IdVec<HirExpr>, id: Id<HirExpr>) {
    // Step 1: fold children first (bottom-up)
    HirExpr::for_children_mut(exprs, id, |exprs, child_id| {
        const_fold_expr(exprs, child_id);
    });

    // Step 2: fold this node
    fold_node(exprs, id);
}

/// Try to fold a single expression node. Only `Binary` and `Unary` nodes
/// with constant children can be folded.
fn fold_node(exprs: &mut IdVec<HirExpr>, id: Id<HirExpr>) {
    // Clone to avoid borrow conflicts with the pool
    let kind = exprs[id].kind.clone();

    match kind {
        HirExprKind::Binary { op, lhs, rhs } => {
            let lhs_kind = exprs[lhs].kind.clone();
            let rhs_kind = exprs[rhs].kind.clone();
            if let (HirExprKind::Const(a), HirExprKind::Const(b)) = (&lhs_kind, &rhs_kind)
            {
                if let Some(result) = fold_binary(op, a, b) {
                    let ty = result.ty();
                    exprs[id].kind = HirExprKind::Const(result);
                    exprs[id].ty = ty;
                }
            }
        }
        HirExprKind::Unary { op, operand } => {
            let operand_kind = exprs[operand].kind.clone();
            if let HirExprKind::Const(val) = &operand_kind {
                if let Some(result) = fold_unary(op, val) {
                    let ty = result.ty();
                    exprs[id].kind = HirExprKind::Const(result);
                    exprs[id].ty = ty;
                }
            }
        }
        _ => {}
    }
}

// ── Folding logic ─────────────────────────────────────────

/// Fold a binary operation with two constant operands.
///
/// Returns `None` if the operation cannot be folded (mixed types,
/// non-numeric types for arithmetic, divide-by-zero, overflow, etc.).
#[must_use]
fn fold_binary(op: BinaryOp, a: &Value, b: &Value) -> Option<Value> {
    match (op, a, b) {
        // ── Int arithmetic ──────────────────────────────
        (BinaryOp::Add, Value::Int(a), Value::Int(b)) => {
            Some(Value::Int(a.checked_add(*b)?))
        }
        (BinaryOp::Sub, Value::Int(a), Value::Int(b)) => {
            Some(Value::Int(a.checked_sub(*b)?))
        }

        // ── Int comparisons ─────────────────────────────
        (BinaryOp::Eq, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a == b)),
        (BinaryOp::Ne, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a != b)),
        (BinaryOp::Lt, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a < b)),
        (BinaryOp::Gt, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a > b)),
        (BinaryOp::Le, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a <= b)),
        (BinaryOp::Ge, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a >= b)),

        // ── Float arithmetic ────────────────────────────
        (BinaryOp::Add, Value::Float(a), Value::Float(b)) => {
            Some(Value::Float(a + b))
        }
        (BinaryOp::Sub, Value::Float(a), Value::Float(b)) => {
            Some(Value::Float(a - b))
        }

        // ── Float comparisons ───────────────────────────
        (BinaryOp::Eq, Value::Float(a), Value::Float(b)) => Some(Value::Bool(a == b)),
        (BinaryOp::Ne, Value::Float(a), Value::Float(b)) => Some(Value::Bool(a != b)),
        (BinaryOp::Lt, Value::Float(a), Value::Float(b)) => Some(Value::Bool(a < b)),
        (BinaryOp::Gt, Value::Float(a), Value::Float(b)) => Some(Value::Bool(a > b)),
        (BinaryOp::Le, Value::Float(a), Value::Float(b)) => Some(Value::Bool(a <= b)),
        (BinaryOp::Ge, Value::Float(a), Value::Float(b)) => Some(Value::Bool(a >= b)),

        // ── Bool logical ────────────────────────────────
        (BinaryOp::And, Value::Bool(a), Value::Bool(b)) => Some(Value::Bool(*a && *b)),
        (BinaryOp::Or, Value::Bool(a), Value::Bool(b)) => Some(Value::Bool(*a || *b)),
        (BinaryOp::Eq, Value::Bool(a), Value::Bool(b)) => Some(Value::Bool(a == b)),
        (BinaryOp::Ne, Value::Bool(a), Value::Bool(b)) => Some(Value::Bool(a != b)),

        // ── Not foldable ────────────────────────────────
        _ => None,
    }
}

/// Fold a unary operation with a constant operand.
///
/// Returns `None` if the operation cannot be folded.
#[must_use]
fn fold_unary(op: UnaryOp, val: &Value) -> Option<Value> {
    match (op, val) {
        (UnaryOp::Neg, Value::Int(v)) => Some(Value::Int(v.checked_neg()?)),
        (UnaryOp::Neg, Value::Float(v)) => Some(Value::Float(-v)),
        (UnaryOp::Not, Value::Bool(v)) => Some(Value::Bool(!v)),
        _ => None,
    }
}

// ── Helpers ───────────────────────────────────────────────

/// Collect all `Id<HirExpr>` values reachable from a statement list.
fn body_expr_ids(stmts: &[HirStmt]) -> Vec<Id<HirExpr>> {
    let mut ids = Vec::new();
    for stmt in stmts {
        stmt_collect_ids(stmt, &mut ids);
    }
    ids
}

/// Collect all `Id<HirExpr>` values reachable from a single statement,
/// recursing into nested blocks.
fn stmt_collect_ids(stmt: &HirStmt, ids: &mut Vec<Id<HirExpr>>) {
    match stmt {
        HirStmt::Expr(id) => ids.push(*id),
        HirStmt::Block(block) => {
            for s in block.stmts.iter() {
                stmt_collect_ids(s, ids);
            }
        }
        HirStmt::Binding { value, .. } => ids.push(*value),
        HirStmt::Launch { call } => ids.push(*call),
        HirStmt::Fork { call } => ids.push(*call),
        HirStmt::Send { loco, call } => {
            ids.push(*loco);
            ids.push(*call);
        }
    }
}

// ── Tests ─────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{BinaryOp, Literal, UnaryOp};
    use crate::recode::hir::{HirBlock, HirExpr, HirExprKind, HirStmt, ProcHir, Value};
    use crate::recode::id_vec::IdVec;
    use crate::recode::ty::Ty;
    use chumsky::span::{SimpleSpan, Span};
    use std::sync::Arc;

    // ── Helpers ──────────────────────────────────────────

    fn int_lit(exprs: &mut IdVec<HirExpr>, val: i64) -> Id<HirExpr> {
        let id = exprs.allocate();
        exprs.assign(
            &id,
            HirExpr {
                kind: HirExprKind::Const(Value::Int(val)),
                ty: Ty::Int,
                span: SimpleSpan::new((), 0..0),
            },
        );
        id
    }

    fn float_lit(exprs: &mut IdVec<HirExpr>, val: f64) -> Id<HirExpr> {
        let id = exprs.allocate();
        exprs.assign(
            &id,
            HirExpr {
                kind: HirExprKind::Const(Value::Float(val)),
                ty: Ty::Float,
                span: SimpleSpan::new((), 0..0),
            },
        );
        id
    }

    fn bool_lit(exprs: &mut IdVec<HirExpr>, val: bool) -> Id<HirExpr> {
        let id = exprs.allocate();
        exprs.assign(
            &id,
            HirExpr {
                kind: HirExprKind::Const(Value::Bool(val)),
                ty: Ty::Bool,
                span: SimpleSpan::new((), 0..0),
            },
        );
        id
    }

    fn bin_expr(
        exprs: &mut IdVec<HirExpr>,
        op: BinaryOp,
        lhs: Id<HirExpr>,
        rhs: Id<HirExpr>,
        ty: Ty,
    ) -> Id<HirExpr> {
        let id = exprs.allocate();
        exprs.assign(
            &id,
            HirExpr {
                kind: HirExprKind::Binary { op, lhs, rhs },
                ty,
                span: SimpleSpan::new((), 0..0),
            },
        );
        id
    }

    fn unary_expr(
        exprs: &mut IdVec<HirExpr>,
        op: UnaryOp,
        operand: Id<HirExpr>,
        ty: Ty,
    ) -> Id<HirExpr> {
        let id = exprs.allocate();
        exprs.assign(
            &id,
            HirExpr {
                kind: HirExprKind::Unary { op, operand },
                ty,
                span: SimpleSpan::new((), 0..0),
            },
        );
        id
    }

    fn make_proc(exprs: IdVec<HirExpr>, body: HirBlock) -> ProcHir {
        ProcHir {
            kind: Default::default(),
            exprs,
            body,
        }
    }

    fn block_of_stmts(stmts: Vec<HirStmt>) -> HirBlock {
        HirBlock {
            stmts: Arc::from(stmts),
        }
    }

    fn assert_lit(phir: &ProcHir, id: Id<HirExpr>, expected: Literal) {
        let val: Value = expected.into();
        match &phir.exprs[id].kind {
            HirExprKind::Const(found) => assert_eq!(*found, val),
            other => panic!("expected Const({val:?}), got {other:?}"),
        }
    }

    fn assert_ty(phir: &ProcHir, id: Id<HirExpr>, expected: Ty) {
        assert_eq!(phir.exprs[id].ty, expected);
    }

    // ── Binary arithmetic ───────────────────────────────

    #[test]
    fn fold_add() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 2);
        let b = int_lit(&mut exprs, 3);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Int(5));
        assert_ty(&phir, c, Ty::Int);
    }

    #[test]
    fn fold_sub() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 10);
        let b = int_lit(&mut exprs, 7);
        let c = bin_expr(&mut exprs, BinaryOp::Sub, a, b, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Int(3));
    }

    #[test]
    fn fold_nested_arith() {
        // (2 + 3) - 1  →  4
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 2);
        let b = int_lit(&mut exprs, 3);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let d = int_lit(&mut exprs, 1);
        let e = bin_expr(&mut exprs, BinaryOp::Sub, c, d, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(e)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, e, Literal::Int(4));
    }

    #[test]
    fn fold_deep_tree() {
        // ((1 + 2) + (3 + 4)) + 5  →  15
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 1);
        let b = int_lit(&mut exprs, 2);
        let ab = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let c = int_lit(&mut exprs, 3);
        let d = int_lit(&mut exprs, 4);
        let cd = bin_expr(&mut exprs, BinaryOp::Add, c, d, Ty::Int);
        let ab_cd = bin_expr(&mut exprs, BinaryOp::Add, ab, cd, Ty::Int);
        let e = int_lit(&mut exprs, 5);
        let root = bin_expr(&mut exprs, BinaryOp::Add, ab_cd, e, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(root)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, root, Literal::Int(15));
    }

    // ── Binary comparisons ──────────────────────────────

    #[test]
    fn fold_int_lt() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 3);
        let b = int_lit(&mut exprs, 7);
        let c = bin_expr(&mut exprs, BinaryOp::Lt, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
        assert_ty(&phir, c, Ty::Bool);
    }

    #[test]
    fn fold_int_eq() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 5);
        let b = int_lit(&mut exprs, 5);
        let c = bin_expr(&mut exprs, BinaryOp::Eq, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
    }

    #[test]
    fn fold_int_ne() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 5);
        let b = int_lit(&mut exprs, 3);
        let c = bin_expr(&mut exprs, BinaryOp::Ne, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
    }

    #[test]
    fn fold_int_ge() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 7);
        let b = int_lit(&mut exprs, 3);
        let c = bin_expr(&mut exprs, BinaryOp::Ge, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
    }

    // ── Float ───────────────────────────────────────────

    #[test]
    fn fold_float_add() {
        let mut exprs = IdVec::new();
        let a = float_lit(&mut exprs, 1.5);
        let b = float_lit(&mut exprs, 2.5);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Float);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Float(4.0));
        assert_ty(&phir, c, Ty::Float);
    }

    #[test]
    fn fold_float_lt() {
        let mut exprs = IdVec::new();
        let a = float_lit(&mut exprs, 1.5);
        let b = float_lit(&mut exprs, 2.5);
        let c = bin_expr(&mut exprs, BinaryOp::Lt, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
        assert_ty(&phir, c, Ty::Bool);
    }

    #[test]
    fn fold_float_eq() {
        let mut exprs = IdVec::new();
        let a = float_lit(&mut exprs, 3.14);
        let b = float_lit(&mut exprs, 3.14);
        let c = bin_expr(&mut exprs, BinaryOp::Eq, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
    }

    // ── Bool logical ────────────────────────────────────

    #[test]
    fn fold_bool_and() {
        let mut exprs = IdVec::new();
        let a = bool_lit(&mut exprs, true);
        let b = bool_lit(&mut exprs, false);
        let c = bin_expr(&mut exprs, BinaryOp::And, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(false));
        assert_ty(&phir, c, Ty::Bool);
    }

    #[test]
    fn fold_bool_or() {
        let mut exprs = IdVec::new();
        let a = bool_lit(&mut exprs, true);
        let b = bool_lit(&mut exprs, false);
        let c = bin_expr(&mut exprs, BinaryOp::Or, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
    }

    #[test]
    fn fold_bool_eq() {
        let mut exprs = IdVec::new();
        let a = bool_lit(&mut exprs, true);
        let b = bool_lit(&mut exprs, true);
        let c = bin_expr(&mut exprs, BinaryOp::Eq, a, b, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, c, Literal::Bool(true));
    }

    // ── Unary ───────────────────────────────────────────

    #[test]
    fn fold_neg_int() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 42);
        let b = unary_expr(&mut exprs, UnaryOp::Neg, a, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(b)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, b, Literal::Int(-42));
        assert_ty(&phir, b, Ty::Int);
    }

    #[test]
    fn fold_neg_float() {
        let mut exprs = IdVec::new();
        let a = float_lit(&mut exprs, 3.14);
        let b = unary_expr(&mut exprs, UnaryOp::Neg, a, Ty::Float);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(b)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, b, Literal::Float(-3.14));
        assert_ty(&phir, b, Ty::Float);
    }

    #[test]
    fn fold_not_bool() {
        let mut exprs = IdVec::new();
        let a = bool_lit(&mut exprs, true);
        let b = unary_expr(&mut exprs, UnaryOp::Not, a, Ty::Bool);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(b)]));

        const_fold_proc(&mut phir);

        assert_lit(&phir, b, Literal::Bool(false));
        assert_ty(&phir, b, Ty::Bool);
    }

    // ── Non-foldable ────────────────────────────────────

    #[test]
    fn no_fold_mixed_types() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 5);
        let b = float_lit(&mut exprs, 3.0);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Error);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        // Stays as Binary (non-foldable — mixed Int + Float)
        assert!(matches!(phir.exprs[c].kind, HirExprKind::Binary { .. }));
    }

    #[test]
    fn no_fold_non_const_operand() {
        let mut exprs = IdVec::new();
        // A non-literal node: block expression with just a float literal
        let inner = float_lit(&mut exprs, 3.0);
        let block_expr = {
            let id = exprs.allocate();
            exprs.assign(
                &id,
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        stmts: Arc::new([HirStmt::Expr(inner)]),
                    }),
                    ty: Ty::Float,
                    span: SimpleSpan::new((), 0..0),
                },
            );
            id
        };
        // Now a = 5 (literal), b = block(3.0) (non-literal block)
        // 5 + block(3.0) should NOT fold
        let a = int_lit(&mut exprs, 5);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, block_expr, Ty::Float);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        // The inner float stays as a literal, but the outer binary
        // should not fold because the RHS is a Block, not a Lit
        assert_lit(&phir, inner, Literal::Float(3.0));
        assert!(matches!(phir.exprs[c].kind, HirExprKind::Binary { .. }));
    }

    // ── Block expressions ───────────────────────────────

    #[test]
    fn fold_inside_block_expr() {
        // { 2 + 3 } → { 5 }
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 2);
        let b = int_lit(&mut exprs, 3);
        let sum = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let block_id = {
            let id = exprs.allocate();
            exprs.assign(
                &id,
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        stmts: Arc::new([HirStmt::Expr(sum)]),
                    }),
                    ty: Ty::Int,
                    span: SimpleSpan::new((), 0..0),
                },
            );
            id
        };
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(block_id)]));

        const_fold_proc(&mut phir);

        // The inner binary is folded
        assert_lit(&phir, sum, Literal::Int(5));
        // The block expression itself is unchanged (we don't evaluate blocks)
        assert!(matches!(phir.exprs[block_id].kind, HirExprKind::Block(_)));
    }

    #[test]
    fn fold_inside_nested_blocks() {
        // { let x = { 1 + 2 }; x + 3 }
        // The { 1 + 2 } block has a folded inner binary
        // x + 3 stays unfolded (BindRef is not literal)
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 1);
        let b = int_lit(&mut exprs, 2);
        let inner_sum = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let inner_block = {
            let id = exprs.allocate();
            exprs.assign(
                &id,
                HirExpr {
                    kind: HirExprKind::Block(HirBlock {
                        stmts: Arc::new([HirStmt::Expr(inner_sum)]),
                    }),
                    ty: Ty::Int,
                    span: SimpleSpan::new((), 0..0),
                },
            );
            id
        };
        let c = int_lit(&mut exprs, 3);
        // Final expression: inner_block + 3
        let outer_bin = bin_expr(&mut exprs, BinaryOp::Add, inner_block, c, Ty::Int);
        let mut phir = make_proc(
            exprs,
            block_of_stmts(vec![HirStmt::Expr(outer_bin)]),
        );

        const_fold_proc(&mut phir);

        // inner_sum is folded
        assert_lit(&phir, inner_sum, Literal::Int(3));
        // outer_bin stays Binary (inner_block is a Block, not Lit)
        assert!(matches!(phir.exprs[outer_bin].kind, HirExprKind::Binary { .. }));
    }

    // ── Safety: overflow ───────────────────────────────

    #[test]
    fn no_fold_overflow() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, i64::MAX);
        let b = int_lit(&mut exprs, 1);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);

        // i64::MAX + 1 overflows → left unfolded
        assert!(matches!(phir.exprs[c].kind, HirExprKind::Binary { .. }));
    }

    #[test]
    fn no_fold_neg_overflow() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, i64::MIN);
        let b = unary_expr(&mut exprs, UnaryOp::Neg, a, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(b)]));

        const_fold_proc(&mut phir);

        // -i64::MIN overflows → left unfolded
        assert!(matches!(phir.exprs[b].kind, HirExprKind::Unary { .. }));
    }

    // ── Idempotency ────────────────────────────────────

    #[test]
    fn idempotent() {
        let mut exprs = IdVec::new();
        let a = int_lit(&mut exprs, 2);
        let b = int_lit(&mut exprs, 3);
        let c = bin_expr(&mut exprs, BinaryOp::Add, a, b, Ty::Int);
        let mut phir = make_proc(exprs, block_of_stmts(vec![HirStmt::Expr(c)]));

        const_fold_proc(&mut phir);
        const_fold_proc(&mut phir); // second pass
        const_fold_proc(&mut phir); // third pass

        // Still correct after multiple passes
        assert_lit(&phir, c, Literal::Int(5));
    }
}

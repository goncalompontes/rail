use std::collections::HashSet;

use chumsky::container::Seq;
use lasso::Spur;

use crate::{
    parser::expr,
    recode::{
        hir::{HirBlock, HirExpr, HirExprKind, HirStmt, HirTerminator, IdMap},
        id_vec::{Id, IdVec},
        ty::BindDef,
    },
};

fn dce_block(block: &mut HirBlock) {
    // we create a set of all live veriables, this is used to compute purity
    //let set = HashSet::new();
}

fn block_insert_reachable(block: &HirBlock, live: &mut HashSet<Id<BindDef>>) {
    if let HirTerminator::Expr(id) = block.terminator {
        expr_insert_reachable(&block.exprs, id, live);
    }

    block.stmts.iter().rev().for_each(|stmt| {
        stmt_insert_reachable(&block.exprs, stmt, live);
    });
}

fn stmt_insert_reachable(exprs: &IdVec<HirExpr>, stmt: &HirStmt, live: &mut HashSet<Id<BindDef>>) {
    match stmt {
        HirStmt::Binding { id, value, .. } => {
            if live.contains(id) {
                expr_insert_reachable(exprs, *value, live);
            }
        }
        HirStmt::Expr(id) => todo!(),
        HirStmt::Block(hir_block) => todo!(),
        HirStmt::Launch { call } => todo!(),
        HirStmt::Fork { call } => todo!(),
        HirStmt::Send { loco, call } => todo!(),
    }
}

fn expr_insert_reachable(exprs: &IdVec<HirExpr>, id: Id<HirExpr>, live: &mut HashSet<Id<BindDef>>) {
    exprs.for_children(id, |exprs, id| expr_insert_reachable(exprs, id, live));

    match &exprs.get(&id).kind {
        HirExprKind::BindRef { id, .. } => {
            live.insert(*id);
        }
        HirExprKind::Block(block) => block_insert_reachable(block, live),
        _ => {}
    }
}

fn block_is_live(block: &HirBlock, live: &HashSet<Id<BindDef>>) -> bool {
    if let HirTerminator::Expr(id) = block.terminator
        && expr_is_live(&block.exprs, id, live)
    {
        return true;
    };

    block
        .stmts
        .iter()
        .rev()
        .any(|stmt| stmt_is_live(&block.exprs, stmt, live))
}

fn stmt_is_live(exprs: &IdVec<HirExpr>, stmt: &HirStmt, live: &HashSet<Id<BindDef>>) -> bool {
    match stmt {
        HirStmt::Expr(id) => expr_is_live(exprs, *id, live),
        HirStmt::Block(block) => block_is_live(block, live),
        HirStmt::Binding { id, value, .. } => {
            live.contains(id) || expr_is_live(exprs, *value, live)
        }
        HirStmt::Launch { .. } | HirStmt::Fork { .. } | HirStmt::Send { .. } => true,
    }
}

fn expr_is_live(exprs: &IdVec<HirExpr>, id: Id<HirExpr>, live: &HashSet<Id<BindDef>>) -> bool {
    match &exprs.get(&id).kind {
        HirExprKind::Const(..) | HirExprKind::BindRef { .. } => false,
        HirExprKind::Call { .. } => true,
        HirExprKind::IntrinsicCall(intrinsic_call) => {
            // we need to special case this
            true
        }
        HirExprKind::FieldAccess {
            receiver,
            comp,
            field,
        } => expr_is_live(exprs, *receiver, live),
        HirExprKind::MakeComposite { ty, args } => {
            args.iter().any(|arg| expr_is_live(exprs, *arg, live))
        }
        HirExprKind::Binary { op, lhs, rhs } => {
            expr_is_live(exprs, *lhs, live) || expr_is_live(exprs, *rhs, live)
        }
        HirExprKind::Unary { op, operand } => expr_is_live(exprs, *operand, live),
        HirExprKind::If { cond, then, else_ } => {
            expr_is_live(exprs, *cond, live)
                || expr_is_live(exprs, *then, live)
                || else_.is_some_and(|else_| expr_is_live(exprs, else_, live))
        }
        HirExprKind::Block(block) => block_is_live(block, live),
    }
}

use std::{collections::HashSet, convert::identity};

use crate::recode::{
    hir::{HirBlock, HirExpr, HirExprKind, HirStmt, HirTerminator},
    id_vec::{Id, IdVec},
    ty::BindDef,
};

fn dce_block(block: &mut HirBlock, live: &mut HashSet<Id<BindDef>>, used: bool) -> bool {
    // insert all vars used in terminator if this block is used
    let dead_terminator = if let HirTerminator::Expr(id) = block.terminator {
        dce_expr(&mut block.exprs, id, live, used)
    } else {
        true
    };

    block
        .stmts
        .iter_mut()
        .enumerate()
        .rev()
        .map(|(idx, stmt)| (idx, dce_stmt(&mut block.exprs, stmt, live)))
        .collect::<Vec<_>>()
        .iter()
        .copied()
        .for_each(|(idx, dead)| {
            if dead {
                block.stmts.remove(idx);
            }
        });

    block.stmts.is_empty() && dead_terminator && !used
}

fn dce_stmt(
    exprs: &mut IdVec<HirExpr>,
    stmt: &mut HirStmt,
    live: &mut HashSet<Id<BindDef>>,
) -> bool {
    match stmt {
        HirStmt::Expr(id) => dce_expr(exprs, *id, live, false),
        HirStmt::Block(block) => dce_block(block, live, false),
        HirStmt::Binding { id, value, .. } => dce_expr(exprs, *value, live, live.contains(id)),
        HirStmt::Launch { call: id } | HirStmt::Fork { call: id } => {
            dce_expr(exprs, *id, live, true);
            false
        }
        HirStmt::Send { loco, call } => {
            dce_expr(exprs, *loco, live, true);
            dce_expr(exprs, *call, live, true);
            false
        }
    }
}

// return type says if this expression is dead
fn dce_expr(
    exprs: &mut IdVec<HirExpr>,
    id: Id<HirExpr>,
    live: &mut HashSet<Id<BindDef>>,
    used: bool,
) -> bool {
    match &mut exprs.get_mut(&id).kind {
        HirExprKind::BindRef { id, .. } => {
            if used {
                live.insert(*id);
            }
            !used
        }
        HirExprKind::Block(block) => dce_block(block, live, used) && !used,
        HirExprKind::Const(..) => !used,
        HirExprKind::Call { args, .. } => {
            args.clone().iter().for_each(|arg| {
                dce_expr(exprs, *arg, live, used);
            });
            false
        }
        HirExprKind::IntrinsicCall(..) => {
            // this can be improved
            false
        }
        HirExprKind::FieldAccess { receiver, .. } => {
            let receiver = *receiver;
            dce_expr(exprs, receiver, live, used)
        }
        HirExprKind::MakeComposite { args, .. } => args
            .clone()
            .iter()
            .fold(!used, |dead, arg| dead && dce_expr(exprs, *arg, live, used)),
        HirExprKind::Binary { lhs, rhs, .. } => {
            let lhs = *lhs;
            let rhs = *rhs;
            dce_expr(exprs, lhs, live, used) && dce_expr(exprs, rhs, live, used) && !used
        }
        HirExprKind::Unary { operand, .. } => {
            let id = *operand;
            dce_expr(exprs, id, live, used) && !used
        }
        HirExprKind::If { cond, then, else_ } => {
            let cond = *cond;
            let then_id = *then;
            let else_id = *else_;
            dce_expr(exprs, cond, live, used)
                && dce_expr(exprs, then_id, live, used)
                && (else_id).is_none_or(|else_| dce_expr(exprs, else_, live, used))
                && !used
        }
    }
}

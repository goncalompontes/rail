//! Dead code elimination pass — removes unreachable procedures and unused bindings.
use std::collections::HashSet;

use crate::{
    core::id::Id,
    core::id_vec::IdVec,
    semantic::ir::program::{HirBlock, HirExpr, HirExprKind, HirProgram, HirStmt, HirTerminator},
    semantic::ir::ty::BindDef,
};

pub fn apply(program: &mut HirProgram) -> bool {
    let mut changed = false;
    for phir in program.proc_bodies.iter_mut() {
        let mut live = HashSet::new();
        dce_block(&mut phir.body, &mut live, true, &mut changed);
    }
    changed
}

fn dce_block(
    block: &mut HirBlock,
    live: &mut HashSet<Id<BindDef>>,
    used: bool,
    changed: &mut bool,
) -> bool {
    let dead_terminator = if let HirTerminator::Expr(id) = block.terminator {
        dce_expr(&mut block.exprs, id, live, used, changed)
    } else {
        true
    };

    let dead_flags: Vec<bool> = block
        .stmts
        .iter_mut()
        .map(|stmt| dce_stmt(&mut block.exprs, stmt, live, changed))
        .collect();

    // Remove dead statements — iterate in reverse to preserve indices
    let mut any_removed = false;
    for idx in (0..dead_flags.len()).rev() {
        if dead_flags[idx] {
            block.stmts.remove(idx);
            any_removed = true;
        }
    }
    if any_removed {
        *changed = true;
    }

    block.stmts.is_empty() && dead_terminator && !used
}

fn dce_stmt(
    exprs: &mut IdVec<HirExpr>,
    stmt: &mut HirStmt,
    live: &mut HashSet<Id<BindDef>>,
    changed: &mut bool,
) -> bool {
    match stmt {
        HirStmt::Expr(id) => dce_expr(exprs, *id, live, false, changed),
        HirStmt::Block(block) => dce_block(block, live, false, changed),
        HirStmt::Binding { id, value, .. } => {
            dce_expr(exprs, *value, live, live.contains(id), changed)
        }
        HirStmt::Launch { call: id } | HirStmt::Fork { call: id } => {
            dce_expr(exprs, *id, live, true, changed);
            false
        }
        HirStmt::Send { loco, call } => {
            dce_expr(exprs, *loco, live, true, changed);
            dce_expr(exprs, *call, live, true, changed);
            false
        }
    }
}

fn dce_expr(
    exprs: &mut IdVec<HirExpr>,
    id: Id<HirExpr>,
    live: &mut HashSet<Id<BindDef>>,
    used: bool,
    changed: &mut bool,
) -> bool {
    match &mut exprs.get_mut(&id).kind {
        HirExprKind::BindRef { id, .. } => {
            if used {
                live.insert(*id);
            }
            !used
        }
        HirExprKind::Block(block) => dce_block(block, live, used, changed) && !used,
        HirExprKind::Const(..) => !used,
        HirExprKind::Call { args, .. } => {
            args.clone().iter().for_each(|arg| {
                dce_expr(exprs, *arg, live, used, changed);
            });
            false
        }
        HirExprKind::IntrinsicCall(..) => {
            false
        }
        HirExprKind::FieldAccess { receiver, .. } => {
            let receiver = *receiver;
            dce_expr(exprs, receiver, live, used, changed)
        }
        HirExprKind::MakeComposite { args, .. } => args
            .clone()
            .iter()
            .fold(!used, |dead, arg| dead && dce_expr(exprs, *arg, live, used, changed)),
        HirExprKind::Binary { lhs, rhs, .. } => {
            let lhs = *lhs;
            let rhs = *rhs;
            dce_expr(exprs, lhs, live, used, changed)
                && dce_expr(exprs, rhs, live, used, changed)
                && !used
        }
        HirExprKind::Unary { operand, .. } => {
            let id = *operand;
            dce_expr(exprs, id, live, used, changed) && !used
        }
        HirExprKind::If { cond, then, else_ } => {
            let cond = *cond;
            let then_id = *then;
            let else_id = *else_;
            dce_expr(exprs, cond, live, used, changed)
                && dce_expr(exprs, then_id, live, used, changed)
                && (else_id).is_none_or(|else_| dce_expr(exprs, else_, live, used, changed))
                && !used
        }
    }
}

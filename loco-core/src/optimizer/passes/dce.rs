//! Dead code elimination pass — removes unreachable procedures and unused bindings.
use std::collections::HashSet;

use crate::{
    core::id::Id,
    core::id_vec::IdVec,
    semantic::ir::program::{HirBlock, HirExpr, HirExprKind, HirProgram, HirStmt, HirTerminator},
    semantic::ir::ty::{BindDef, ProcDef, ProcKind},
};

pub fn apply(program: &mut HirProgram) -> bool {
    let mut changed = false;
    for phir in program.proc_bodies.iter_mut() {
        let mut live = HashSet::new();
        dce_block(&mut phir.body, &mut live, true, &mut changed);
    }
    if remove_dead_procs(program) {
        changed = true;
    }
    changed
}

/// Removes procs no longer reachable from any root (`startup`, event
/// handlers, every `route`/`automation` declaration) or `Call`/`Launch`/
/// `Fork`/`Send` site anywhere in the program. Needed because `specialize`
/// rewrites a call to target a freshly-specialized proc, leaving the
/// original generic proc's body behind with no more callers — without
/// this, that orphaned body still gets lowered (every proc becomes its
/// own EXRAIL sequence) and can fail to lower on a construct only the
/// *specialized* copy actually resolves (e.g. a `let`-bound value that
/// specialization turned into a constant).
///
/// `route`/`automation` procs are always roots regardless of the
/// call/launch/fork/send graph: by design they're never invoked from
/// other Rail code (there is no Rail-level syntax to call one) — they
/// exist to be selected externally via WiThrottle/JMRI, exactly like
/// `startup` and event handlers. Without this, every `route`/`automation`
/// in a program is unconditionally treated as dead code and its body is
/// silently dropped from the generated EXRAIL with no error or warning.
fn remove_dead_procs(program: &mut HirProgram) -> bool {
    let mut reachable: HashSet<Id<ProcDef>> = HashSet::new();
    if let Some(startup) = program.startup_proc {
        reachable.insert(startup);
    }
    for handler in &program.event_handlers {
        reachable.insert(handler.proc_id);
    }
    for id in program.proc_bodies.keys() {
        if matches!(program.proc_bodies.get(id).map(|p| p.kind), Some(ProcKind::Route | ProcKind::Automation)) {
            reachable.insert(id);
        }
    }
    for proc in program.proc_bodies.iter() {
        collect_called_procs(&proc.body, &mut reachable);
    }

    let dead_ids: Vec<Id<ProcDef>> = program
        .proc_bodies
        .keys()
        .filter(|id| !reachable.contains(id))
        .collect();
    let mut changed = false;
    for id in dead_ids {
        program.proc_bodies.remove(id);
        changed = true;
    }
    changed
}

fn collect_called_procs(block: &HirBlock, reachable: &mut HashSet<Id<ProcDef>>) {
    for stmt in &block.stmts {
        collect_called_procs_stmt(&block.exprs, stmt, reachable);
    }
    if let HirTerminator::Expr(id) = block.terminator {
        collect_called_procs_expr(&block.exprs, id, reachable);
    }
}

fn collect_called_procs_stmt(
    exprs: &IdVec<HirExpr>,
    stmt: &HirStmt,
    reachable: &mut HashSet<Id<ProcDef>>,
) {
    match stmt {
        HirStmt::Expr(id)
        | HirStmt::Binding { value: id, .. }
        | HirStmt::Launch { call: id }
        | HirStmt::Fork { call: id } => collect_called_procs_expr(exprs, *id, reachable),
        HirStmt::Block(block) => collect_called_procs(block, reachable),
        HirStmt::Send { loco, call } => {
            collect_called_procs_expr(exprs, *loco, reachable);
            collect_called_procs_expr(exprs, *call, reachable);
        }
    }
}

fn collect_called_procs_expr(
    exprs: &IdVec<HirExpr>,
    id: Id<HirExpr>,
    reachable: &mut HashSet<Id<ProcDef>>,
) {
    match &exprs[id].kind {
        HirExprKind::Call { callee, .. } => {
            reachable.insert(*callee);
        }
        HirExprKind::Block(block) => {
            // Recurse via our own walker (visits the terminator too) rather
            // than `for_children`'s, which only visits `stmts`.
            collect_called_procs(block, reachable);
            return;
        }
        _ => {}
    }
    exprs.for_children(id, |exprs, child| {
        collect_called_procs_expr(exprs, child, reachable);
    });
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

    // Liveness must be computed backward: a binding's uses always occur
    // later in source order, so `live` needs to already reflect them by
    // the time the binding itself is checked — walking forward would
    // judge every binding dead before its later uses are ever seen.
    let n = block.stmts.len();
    let mut dead_flags = vec![false; n];
    for idx in (0..n).rev() {
        dead_flags[idx] = dce_stmt(&mut block.exprs, &mut block.stmts[idx], live, changed);
    }

    // Remove dead statements — iterate in reverse to preserve indices
    // (a separate concern from the liveness-direction fix above: this is
    // just index-safety for `Vec::remove`).
    let mut any_removed = false;
    for idx in (0..n).rev() {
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
        HirExprKind::IntrinsicCall(ic) => {
            // Never dead (side-effecting), but its operands must always be
            // marked live regardless of `used` — an intrinsic call standing
            // alone as a statement is visited with `used = false`, yet its
            // device/argument bindings are still genuinely needed to
            // perform the call.
            let mut children = Vec::new();
            ic.for_each_child(|child| children.push(child));
            for child in children {
                dce_expr(exprs, child, live, true, changed);
            }
            false
        }
        HirExprKind::FreeIntrinsicCall(fc) => {
            // Same rationale as `IntrinsicCall` above — free intrinsics
            // (`delay(ms)`) are side-effecting statements, never dead.
            let mut children = Vec::new();
            fc.for_each_child(|child| children.push(child));
            for child in children {
                dce_expr(exprs, child, live, true, changed);
            }
            false
        }
        HirExprKind::FieldAccess { receiver, .. } => {
            let receiver = *receiver;
            dce_expr(exprs, receiver, live, used, changed)
        }
        HirExprKind::MakeComposite { args, .. } => args.clone().iter().fold(!used, |dead, arg| {
            dead && dce_expr(exprs, *arg, live, used, changed)
        }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::ast::BinaryOp;
    use crate::semantic::ir::device_method::IntrinsicCall;
    use crate::semantic::ir::ty::Ty;
    use crate::semantic::ir::value::Value;

    fn dummy_span() -> crate::shared::span::Span {
        crate::shared::span::dummy_span(0..0)
    }

    fn const_int(exprs: &mut IdVec<HirExpr>, n: i64) -> Id<HirExpr> {
        exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(n)),
            ty: Ty::Int,
            span: dummy_span(),
        })
    }

    fn bind_ref(exprs: &mut IdVec<HirExpr>, id: Id<BindDef>) -> Id<HirExpr> {
        exprs.insert(HirExpr {
            kind: HirExprKind::BindRef {
                name: crate::shared::interner::intern("v"),
                id,
            },
            ty: Ty::Int,
            span: dummy_span(),
        })
    }

    /// §4.1 regression: a binding used only by a *later* statement must
    /// survive — the old forward-order liveness pass judged it dead before
    /// ever seeing that later use.
    #[test]
    fn binding_used_in_later_statement_survives() {
        let mut exprs = IdVec::new();
        let x = Id::new(0);
        let y = Id::new(1);

        let five = const_int(&mut exprs, 5);
        let x_ref = bind_ref(&mut exprs, x);
        let one = const_int(&mut exprs, 1);
        let sum = exprs.insert(HirExpr {
            kind: HirExprKind::Binary {
                op: BinaryOp::Add,
                lhs: x_ref,
                rhs: one,
            },
            ty: Ty::Int,
            span: dummy_span(),
        });
        let y_ref = bind_ref(&mut exprs, y);

        let mut block = HirBlock {
            exprs,
            stmts: vec![
                HirStmt::Binding {
                    id: x,
                    value: five,
                    ty: Ty::Int,
                },
                HirStmt::Binding {
                    id: y,
                    value: sum,
                    ty: Ty::Int,
                },
            ],
            terminator: HirTerminator::Expr(y_ref),
        };

        let mut live = HashSet::new();
        let mut changed = false;
        dce_block(&mut block, &mut live, true, &mut changed);

        assert_eq!(
            block.stmts.len(),
            2,
            "both bindings must survive: {:?}",
            block.stmts
        );
    }

    /// §4.1 regression: a binding used only as an `IntrinsicCall` operand
    /// must survive — the old `IntrinsicCall` arm never recursed into its
    /// operands at all, so such a binding always looked dead.
    #[test]
    fn binding_used_only_as_intrinsic_operand_survives() {
        let mut exprs = IdVec::new();
        let n = Id::new(0);

        let three = const_int(&mut exprs, 3);
        let n_ref = bind_ref(&mut exprs, n);
        let device = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Unit),
            ty: Ty::Unit,
            span: dummy_span(),
        });
        let call = exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::SensorAfter { device, ms: n_ref }),
            ty: Ty::Unit,
            span: dummy_span(),
        });

        let mut block = HirBlock {
            exprs,
            stmts: vec![
                HirStmt::Binding {
                    id: n,
                    value: three,
                    ty: Ty::Int,
                },
                HirStmt::Expr(call),
            ],
            terminator: HirTerminator::Unit,
        };

        let mut live = HashSet::new();
        let mut changed = false;
        dce_block(&mut block, &mut live, true, &mut changed);

        assert_eq!(
            block.stmts.len(),
            2,
            "binding used by IntrinsicCall must survive: {:?}",
            block.stmts
        );
    }

    /// A binding with no uses anywhere must still be removed.
    #[test]
    fn genuinely_dead_binding_removed() {
        let mut exprs = IdVec::new();
        let z = Id::new(0);
        let five = const_int(&mut exprs, 5);

        let mut block = HirBlock {
            exprs,
            stmts: vec![HirStmt::Binding {
                id: z,
                value: five,
                ty: Ty::Int,
            }],
            terminator: HirTerminator::Unit,
        };

        let mut live = HashSet::new();
        let mut changed = false;
        dce_block(&mut block, &mut live, true, &mut changed);

        assert!(
            block.stmts.is_empty(),
            "dead binding should be removed: {:?}",
            block.stmts
        );
        assert!(changed);
    }

    /// Liveness must propagate correctly through a nested block's tail
    /// expression back out to the enclosing scope.
    #[test]
    fn liveness_propagates_through_nested_block_tail() {
        let mut exprs = IdVec::new();
        let x = Id::new(0);
        let five = const_int(&mut exprs, 5);

        let mut inner_exprs = IdVec::new();
        let x_ref = bind_ref(&mut inner_exprs, x);
        let inner_block = HirBlock {
            exprs: inner_exprs,
            stmts: vec![],
            terminator: HirTerminator::Expr(x_ref),
        };
        let block_expr = exprs.insert(HirExpr {
            kind: HirExprKind::Block(inner_block),
            ty: Ty::Int,
            span: dummy_span(),
        });

        let mut block = HirBlock {
            exprs,
            stmts: vec![HirStmt::Binding {
                id: x,
                value: five,
                ty: Ty::Int,
            }],
            terminator: HirTerminator::Expr(block_expr),
        };

        let mut live = HashSet::new();
        let mut changed = false;
        dce_block(&mut block, &mut live, true, &mut changed);

        assert_eq!(
            block.stmts.len(),
            1,
            "x must survive — used via nested block's tail: {:?}",
            block.stmts
        );
    }
}

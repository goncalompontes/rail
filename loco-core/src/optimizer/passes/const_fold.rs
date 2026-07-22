//! Constant folding pass — evaluates constant expressions at compile time.
use std::collections::HashMap;

use crate::{
    core::id::Id,
    core::id_vec::IdVec,
    parser::ast::{BinaryOp, UnaryOp},
    semantic::check::store::DefStore,
    semantic::ir::program::{HirBlock, HirExpr, HirExprKind, HirProgram, HirStmt},
    semantic::ir::ty::{BindDef, Ty},
    semantic::ir::value::Value,
};

use super::walk::{WalkItem, walk_block_mut};

pub struct Ctx<'a> {
    pub env: HashMap<Id<BindDef>, Value>,
    pub defs: &'a DefStore,
}

pub fn apply(program: &mut HirProgram) -> bool {
    let mut changed = false;
    let mut env = HashMap::<Id<BindDef>, Value>::new();
    let defs = &program.store;
    let mut ctx = Ctx { env, defs };

    // Fold init bodies and record resolved values for BindRef resolution
    let bind_ids: Vec<_> = program.init_bodies.keys().collect();
    for &bind_id in &bind_ids {
        let body = program.init_bodies.get_mut(bind_id).unwrap();
        const_fold_expr(&mut body.exprs, body.root, &mut ctx, &mut changed);
        if let HirExprKind::Const(value) = &body.exprs[body.root].kind {
            ctx.env.insert(bind_id, value.clone());
        }
    }

    for proc in program.proc_bodies.iter_mut() {
        const_fold_block(&mut proc.body, &mut ctx, &mut changed);
    }

    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::id_map::IdMap;
    use crate::semantic::check::store::DefStore;
    use crate::semantic::ir::program::{
        HirBlock, HirExpr, HirExprKind, HirProc, HirStmt, HirTerminator,
    };
    use crate::semantic::ir::ty::{BindDef, DeviceDef, DeviceKind, ProcDef, ProcKind};
    use crate::semantic::ir::value::{InitBody, IntrinsicCall, Value};
    use smolvec::SmolVec;

    #[test]
    fn init_body_bind_ref_in_intrinsic_call_resolved() {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: vec![],
        });

        // Init body for t1
        let mut init_exprs1 = IdVec::new();
        let init_root1 = init_exprs1.allocate();
        init_exprs1.assign(
            &init_root1,
            HirExpr {
                kind: HirExprKind::MakeComposite {
                    ty: Ty::Device(device_id),
                    args: vec![].into(),
                },
                ty: Ty::Device(device_id),
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let bind_id1 = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id1,
            InitBody {
                exprs: init_exprs1,
                root: init_root1,
            },
        );

        // Init body for t2
        let mut init_exprs2 = IdVec::new();
        let init_root2 = init_exprs2.allocate();
        init_exprs2.assign(
            &init_root2,
            HirExpr {
                kind: HirExprKind::MakeComposite {
                    ty: Ty::Device(device_id),
                    args: vec![].into(),
                },
                ty: Ty::Device(device_id),
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let bind_id2 = store.insert_bind(BindDef(Ty::Device(device_id)));
        init_bodies.insert(
            bind_id2,
            InitBody {
                exprs: init_exprs2,
                root: init_root2,
            },
        );

        // Proc body with IntrinsicCall containing BindRefs
        let mut body_exprs = IdVec::new();
        let bind_ref1 = body_exprs.allocate();
        body_exprs.assign(
            &bind_ref1,
            HirExpr {
                kind: HirExprKind::BindRef {
                    name: crate::shared::interner::intern("t1"),
                    id: bind_id1,
                },
                ty: Ty::Device(device_id),
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let bind_ref2 = body_exprs.allocate();
        body_exprs.assign(
            &bind_ref2,
            HirExpr {
                kind: HirExprKind::BindRef {
                    name: crate::shared::interner::intern("t2"),
                    id: bind_id2,
                },
                ty: Ty::Device(device_id),
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let cond = body_exprs.allocate();
        body_exprs.assign(
            &cond,
            HirExpr {
                kind: HirExprKind::IntrinsicCall(IntrinsicCall::TurnoutIsClosed {
                    device: bind_ref1,
                }),
                ty: Ty::Condition,
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let mut then_block_exprs = IdVec::new();
        let bind_ref2_inner = then_block_exprs.allocate();
        then_block_exprs.assign(
            &bind_ref2_inner,
            HirExpr {
                kind: HirExprKind::BindRef {
                    name: crate::shared::interner::intern("t2"),
                    id: bind_id2,
                },
                ty: Ty::Device(device_id),
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let throw_call = then_block_exprs.allocate();
        then_block_exprs.assign(
            &throw_call,
            HirExpr {
                kind: HirExprKind::IntrinsicCall(IntrinsicCall::TurnoutThrow {
                    device: bind_ref2_inner,
                }),
                ty: Ty::Unit,
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let then_expr = body_exprs.allocate();
        body_exprs.assign(
            &then_expr,
            HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    exprs: then_block_exprs,
                    stmts: vec![],
                    terminator: HirTerminator::Expr(throw_call),
                }),
                ty: Ty::Unit,
                span: crate::shared::span::dummy_span(0..0),
            },
        );
        let if_expr = body_exprs.allocate();
        body_exprs.assign(
            &if_expr,
            HirExpr {
                kind: HirExprKind::If {
                    cond,
                    then: then_expr,
                    else_: None,
                },
                ty: Ty::Unit,
                span: crate::shared::span::dummy_span(0..0),
            },
        );

        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(if_expr)],
            terminator: HirTerminator::Unit,
        };
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        let mut proc_bodies = IdMap::new();
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );
        let mut program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };

        let changed = apply(&mut program);
        assert!(changed);

        // Verify device BindRefs are preserved (not folded to Const)
        // — device identity must survive for lowerer hardware ID mapping.
        let proc_body2 = &program.proc_bodies.values_mut().next().unwrap().body;
        let cond_id = match proc_body2.stmts[0] {
            HirStmt::Expr(id) => id,
            _ => panic!(),
        };
        let if_expr = &proc_body2.exprs[cond_id];
        match &if_expr.kind {
            HirExprKind::If {
                cond,
                then: _,
                else_: _,
            } => {
                let cond = &proc_body2.exprs[*cond];
                match &cond.kind {
                    HirExprKind::IntrinsicCall(ic) => {
                        match ic {
                            IntrinsicCall::TurnoutIsClosed { device } => {
                                match &proc_body2.exprs[*device].kind {
                                    HirExprKind::BindRef { .. } => {} // device ref preserved
                                    other => panic!("device BindRef was folded: {:?}", other),
                                }
                            }
                            _ => panic!("wrong intrinsic: {:?}", ic),
                        }
                    }
                    other => panic!("cond not IntrinsicCall: {:?}", other),
                }
            }
            other => panic!("not If: {:?}", other),
        }
    }
}

fn const_fold_block(block: &mut HirBlock, ctx: &mut Ctx, changed: &mut bool) {
    walk_block_mut(block, &mut |exprs, item| match item {
        WalkItem::Stmt(stmt) => match stmt {
            HirStmt::Expr(id) => const_fold_expr(exprs, *id, ctx, changed),
            HirStmt::Binding { id, value, .. } => {
                const_fold_expr(exprs, *value, ctx, changed);
                if let HirExprKind::Const(value) = &exprs[*value].kind {
                    ctx.env.insert(*id, value.clone());
                }
            }
            HirStmt::Launch { call } | HirStmt::Fork { call } => {
                const_fold_expr(exprs, *call, ctx, changed);
            }
            HirStmt::Send { loco, call } => {
                const_fold_expr(exprs, *loco, ctx, changed);
                const_fold_expr(exprs, *call, ctx, changed);
            }
            HirStmt::Block(_) => unreachable!("walk_block_mut recurses into Block itself"),
        },
        WalkItem::Terminator(id) => const_fold_expr(exprs, id, ctx, changed),
    });
}

fn const_fold_expr(exprs: &mut IdVec<HirExpr>, id: Id<HirExpr>, ctx: &mut Ctx, changed: &mut bool) {
    // Fold children first (bottom-up)
    exprs.for_children_mut(id, |block, child_id| {
        const_fold_expr(block, child_id, ctx, changed);
    });

    match &mut exprs[id].kind {
        HirExprKind::MakeComposite { ty, args } => {
            let ty = *ty;
            let value = args
                .clone()
                .iter()
                .map(|arg| match &exprs[*arg].kind {
                    HirExprKind::Const(value) => Some(value.clone()),
                    _ => None,
                })
                .collect::<Option<Vec<Value>>>()
                .and_then(|args| match ty {
                    Ty::Composite(def) => Some(Value::Composite {
                        def,
                        fields: args.into(),
                    }),
                    Ty::Device(def) => Some(Value::Device {
                        def,
                        fields: args.into(),
                    }),
                    _ => None,
                });
            if let Some(value) = value {
                exprs.get_mut(&id).kind = HirExprKind::Const(value);
                *changed = true;
            }
        }
        HirExprKind::FieldAccess {
            receiver, field, ..
        } => {
            let receiver = *receiver;
            let field = *field;
            let value = match &exprs[receiver].kind {
                HirExprKind::Const(
                    Value::Composite { fields, .. } | Value::Device { fields, .. },
                ) => Some(fields[field].clone()),
                _ => None,
            };
            if let Some(value) = value {
                exprs.get_mut(&id).kind = HirExprKind::Const(value);
                *changed = true;
            }
        }
        HirExprKind::BindRef { id: bind, .. } => {
            if let Some(value) = ctx.env.get(bind).cloned() {
                // Keep BindRef for device instances — per-instance identity
                // must survive through lowering for correct hardware ID mapping.
                if !matches!(value, Value::Device { .. }) {
                    exprs.get_mut(&id).kind = HirExprKind::Const(value);
                    *changed = true;
                }
            }
        }
        HirExprKind::Binary { op, lhs, rhs } => {
            let op = *op;
            let lhs = *lhs;
            let rhs = *rhs;
            if let Some(value) = const_fold_binary(exprs, lhs, rhs, op) {
                exprs.get_mut(&id).kind = HirExprKind::Const(value);
                *changed = true;
            }
        }
        HirExprKind::Unary { op, operand } => {
            let op = *op;
            let operand = *operand;
            if let Some(value) = const_fold_unary(exprs, operand, op) {
                exprs.get_mut(&id).kind = HirExprKind::Const(value);
                *changed = true;
            }
        }
        HirExprKind::If { cond, then, else_ } => {
            let cond = *cond;
            let then = *then;
            let else_ = else_.map(|id| id);
            if let HirExprKind::Const(Value::Bool(true)) = &exprs[cond].kind {
                let then_kind = exprs[then].kind.clone();
                let then_ty = exprs[then].ty;
                exprs.get_mut(&id).kind = then_kind;
                exprs.get_mut(&id).ty = then_ty;
                *changed = true;
            } else if let HirExprKind::Const(Value::Bool(false)) = &exprs[cond].kind {
                if let Some(else_id) = else_ {
                    let else_kind = exprs[else_id].kind.clone();
                    let else_ty = exprs[else_id].ty;
                    exprs.get_mut(&id).kind = else_kind;
                    exprs.get_mut(&id).ty = else_ty;
                    *changed = true;
                } else {
                    exprs.get_mut(&id).kind = HirExprKind::Const(Value::Unit);
                    exprs.get_mut(&id).ty = Ty::Unit;
                    *changed = true;
                }
            }
        }
        HirExprKind::Block(block) => const_fold_block(block, ctx, changed),
        HirExprKind::IntrinsicCall(_)
        | HirExprKind::FreeIntrinsicCall(_)
        | HirExprKind::Const(_)
        | HirExprKind::Call { .. } => {}
        _ => {}
    }
}

fn const_fold_binary(
    exprs: &mut IdVec<HirExpr>,
    lhs: Id<HirExpr>,
    rhs: Id<HirExpr>,
    op: BinaryOp,
) -> Option<Value> {
    let HirExprKind::Const(lhs) = &exprs.get(&lhs).kind else {
        return None;
    };
    let HirExprKind::Const(rhs) = &exprs.get(&rhs).kind else {
        return None;
    };
    match (op, lhs, rhs) {
        // ── Int arithmetic ──────────────────────────────
        (BinaryOp::Add, Value::Int(a), Value::Int(b)) => Some(Value::Int(a.checked_add(*b)?)),
        (BinaryOp::Sub, Value::Int(a), Value::Int(b)) => Some(Value::Int(a.checked_sub(*b)?)),
        // ── Int comparisons ─────────────────────────────
        (BinaryOp::Eq, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a == b)),
        (BinaryOp::Ne, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a != b)),
        (BinaryOp::Lt, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a < b)),
        (BinaryOp::Gt, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a > b)),
        (BinaryOp::Le, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a <= b)),
        (BinaryOp::Ge, Value::Int(a), Value::Int(b)) => Some(Value::Bool(a >= b)),
        // ── Float arithmetic ────────────────────────────
        (BinaryOp::Add, Value::Float(a), Value::Float(b)) => Some(Value::Float(a + b)),
        (BinaryOp::Sub, Value::Float(a), Value::Float(b)) => Some(Value::Float(a - b)),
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

fn const_fold_unary(exprs: &mut IdVec<HirExpr>, id: Id<HirExpr>, op: UnaryOp) -> Option<Value> {
    let HirExprKind::Const(lhs) = &exprs.get(&id).kind else {
        return None;
    };
    match (op, lhs) {
        (UnaryOp::Neg, Value::Int(v)) => Some(Value::Int(v.checked_neg()?)),
        (UnaryOp::Neg, Value::Float(v)) => Some(Value::Float(-v)),
        (UnaryOp::Not, Value::Bool(v)) => Some(Value::Bool(!v)),
        _ => None,
    }
}

use std::collections::HashMap;

use crate::{
    ast::{BinaryOp, UnaryOp},
    recode::{
        hir::{HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt, Value},
        id_vec::{Id, IdVec},
        store::DefStore,
        ty::{BindDef, Ty},
    },
};

pub struct Ctx<'a> {
    pub env: HashMap<Id<BindDef>, Value>,
    pub defs: &'a DefStore,
}

pub struct ConstFold;

impl ConstFold {
    pub fn apply(hir: &mut HirProgram) -> bool {
        let mut changed = false;
        let env = HashMap::<Id<BindDef>, Value>::new();
        let defs = &hir.store;
        let mut ctx = Ctx { env, defs };
        hir.init_bodies.iter_mut().for_each(|body| {
            const_fold_expr(&mut body.exprs, body.root, &mut ctx, &mut changed);
        });
        for proc in hir.proc_bodies.iter_mut() {
            const_fold_block(&mut proc.body, &mut ctx, &mut changed);
        }
        changed
    }
}

fn const_fold_proc(proc: &mut HirProc, ctx: &mut Ctx, changed: &mut bool) {
    const_fold_block(&mut proc.body, ctx, changed);
}

fn const_fold_block(block: &mut HirBlock, ctx: &mut Ctx, changed: &mut bool) {
    // Recurse into nested blocks
    for stmt in &mut block.stmts {
        match stmt {
            HirStmt::Expr(id) => const_fold_expr(&mut block.exprs, *id, ctx, changed),
            HirStmt::Block(block) => const_fold_block(block, ctx, changed),
            HirStmt::Binding { id, value, .. } => {
                const_fold_expr(&mut block.exprs, *value, ctx, changed);
                if let HirExprKind::Const(value) = &block.exprs[*value].kind {
                    ctx.env.insert(*id, value.clone());
                }
            }
            HirStmt::Launch { call } | HirStmt::Fork { call } => {
                const_fold_expr(&mut block.exprs, *call, ctx, changed);
            }
            HirStmt::Send { loco, call } => {
                const_fold_expr(&mut block.exprs, *loco, ctx, changed);
                const_fold_expr(&mut block.exprs, *call, ctx, changed);
            }
        }
    }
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
            exprs.get_mut(&id).kind = HirExprKind::Const(ctx.env[bind].clone());
            *changed = true;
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
        HirExprKind::IntrinsicCall(_) | HirExprKind::Const(_) | HirExprKind::Call { .. } => {}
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

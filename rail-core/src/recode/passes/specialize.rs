use std::sync::Arc;

use smolvec::SmolVec;

use crate::interner;
use crate::recode::{
    hir::{
        HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt, HirTerminator, IdMap, Value,
    },
    id_vec::{Id, IdVec},
    store::DefStore,
    ty::{BindDef, BindId, ProcDef, ProcKind, Ty},
};

pub type MonoKey = (Id<ProcDef>, Arc<[Value]>);

pub struct MonoCtx<'a> {
    pub cache: Vec<(MonoKey, Id<ProcDef>)>,
    pub store: &'a mut DefStore,
    pub bodies: &'a mut IdMap<ProcDef, HirProc>,
    next_id: u32,
}

/// Run specialization on all procedures in the program.
pub fn specialize(program: &mut HirProgram) -> bool {
    let mut ctx = MonoCtx {
        cache: Vec::new(),
        store: &mut program.store,
        bodies: &mut program.proc_bodies,
        next_id: 0,
    };

    // Collect call site locations to avoid borrow conflicts with bodies
    let mut calls: Vec<(Id<ProcDef>, Id<HirExpr>)> = Vec::new();
    let ids: Vec<Id<ProcDef>> = ctx.bodies.keys().collect();
    for &proc_id in &ids {
        if let Some(phir) = ctx.bodies.get(proc_id) {
            collect_calls_in_block(&phir.body, proc_id, &mut calls);
        }
    }

    let mut changed = false;
    for (proc_id, call_id) in calls {
        changed |= specialize_call(&mut ctx, proc_id, call_id);
    }

    changed
}

fn collect_calls_in_block(
    block: &HirBlock,
    proc_id: Id<ProcDef>,
    out: &mut Vec<(Id<ProcDef>, Id<HirExpr>)>,
) {
    for stmt in &block.stmts {
        match stmt {
            HirStmt::Expr(id) | HirStmt::Binding { value: id, .. } => {
                collect_calls_in_expr(&block.exprs, *id, proc_id, out);
            }
            HirStmt::Block(inner) => collect_calls_in_block(inner, proc_id, out),
            HirStmt::Launch { call } | HirStmt::Fork { call } => {
                collect_calls_in_expr(&block.exprs, *call, proc_id, out);
            }
            HirStmt::Send { loco, call } => {
                collect_calls_in_expr(&block.exprs, *loco, proc_id, out);
                collect_calls_in_expr(&block.exprs, *call, proc_id, out);
            }
        }
    }
}

fn collect_calls_in_expr(
    exprs: &IdVec<HirExpr>,
    id: Id<HirExpr>,
    proc_id: Id<ProcDef>,
    out: &mut Vec<(Id<ProcDef>, Id<HirExpr>)>,
) {
    exprs.for_children(id, |_, child| {
        collect_calls_in_expr(exprs, child, proc_id, out);
    });
    if let HirExprKind::Call { .. } = &exprs[id].kind {
        out.push((proc_id, id));
    }
}

fn specialize_call(ctx: &mut MonoCtx, proc_id: Id<ProcDef>, call_id: Id<HirExpr>) -> bool {
    // Extract info from the call node — callee is Id<ProcDef> directly
    let (callee_id, args) = {
        let phir = ctx.bodies.get(proc_id).unwrap();
        let kind = phir.body.exprs[call_id].kind.clone();
        match &kind {
            HirExprKind::Call { callee, args } => (*callee, args.clone()),
            _ => return false,
        }
    };

    // Skip if callee is already zero-param
    if ctx.store.proc(callee_id).params.is_empty() {
        return false;
    }

    // Re-borrow exprs to collect const args
    let const_args: Arc<[Value]> = {
        let exprs = &ctx.bodies.get(proc_id).unwrap().body.exprs;
        args.iter()
            .map(|arg| match &exprs[*arg].kind {
                HirExprKind::Const(v) => Some(v.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(Into::into)
            .unwrap_or(return false)
    };

    let key: MonoKey = (callee_id, const_args.clone());

    // Check cache
    let new_id = match ctx.cache.iter().find(|(k, _)| k == &key) {
        Some(&(_, id)) => id,
        None => {
            let cloned_body = ctx.bodies.get(callee_id).unwrap().body.clone();
            let id = create_specialized(ctx, callee_id, cloned_body, &const_args);
            ctx.cache.push((key, id));
            id
        }
    };

    // Replace the call site
    let body = ctx.bodies.get_mut(proc_id).unwrap();
    body.body.exprs.get_mut(&call_id).kind = HirExprKind::Const(Value::Proc(new_id));
    body.body.exprs.get_mut(&call_id).ty = Ty::Proc(new_id);

    true
}

fn create_specialized(
    ctx: &mut MonoCtx,
    callee_id: Id<ProcDef>,
    mut cloned_body: HirBlock,
    args: &[Value],
) -> Id<ProcDef> {
    // Read callee info — drop borrow before mutating ctx
    let (kind, name, ret) = {
        let def = ctx.store.proc(callee_id);
        let name_str = interner::resolve(def.name).to_string();
        let name = interner::intern(&format!("{}_{}", name_str, ctx.next_id));

        // Replace each param's BindRef with its const value
        for (i, arg) in args.iter().enumerate() {
            if let Some(&param_id) = def.param_ids.get(i) {
                replace_bindref_in_block(&mut cloned_body, param_id, arg);
            }
        }

        (def.kind, name, def.ret)
    };
    ctx.next_id += 1;

    // Allocate and define the specialized ProcDef
    let new_id = ctx.store.allocate_proc();
    let new_def = ProcDef {
        kind,
        name,
        params: SmolVec::new(),
        param_ids: SmolVec::new(),
        ret,
    };
    ctx.store.define_proc(&new_id, new_def);
    ctx.bodies.insert(
        new_id,
        HirProc {
            kind,
            body: cloned_body,
        },
    );

    new_id
}

fn replace_bindref_in_block(block: &mut HirBlock, target_id: Id<BindDef>, value: &Value) {
    let ids: Vec<Id<HirExpr>> = block.exprs.ids().collect();
    for id in ids {
        let is_match = match &block.exprs[id].kind {
            HirExprKind::BindRef { id: bind_id, .. } => *bind_id == target_id,
            _ => false,
        };
        if is_match {
            let ty = value.ty();
            block.exprs.get_mut(&id).kind = HirExprKind::Const(value.clone());
            block.exprs.get_mut(&id).ty = ty;
        }
    }
    for stmt in block.stmts.iter_mut() {
        if let HirStmt::Block(inner) = stmt {
            replace_bindref_in_block(inner, target_id, value);
        }
    }
}

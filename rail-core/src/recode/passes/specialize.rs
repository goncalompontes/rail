use std::collections::HashMap;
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

#[derive(Debug, Clone, PartialEq)]
pub struct MonoKey(Id<ProcDef>, Arc<[Value]>);

impl MonoKey {
    fn hash(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.0.hash(&mut h); // proc ID
        for v in self.1.iter() {
            std::mem::discriminant(v).hash(&mut h); // which variant
            match v {
                Value::Int(i) => i.hash(&mut h),
                Value::Bool(b) => b.hash(&mut h),
                Value::Float(f) => f.to_bits().hash(&mut h), // f64 doesn't impl Hash
                Value::String(s) => s.hash(&mut h),
                Value::Char(c) => c.hash(&mut h),
                Value::Unit => {}
                Value::Proc(id) => id.hash(&mut h),
                Value::Composite { def, fields } => {
                    def.hash(&mut h);
                    for f in fields.iter() {
                        f.hash(&mut h);
                    }
                }
                Value::Device { def, fields } => {
                    def.hash(&mut h);
                    for f in fields.iter() {
                        f.hash(&mut h);
                    }
                }
            }
        }
        h.finish()
    }
}

pub struct MonoCtx {
    pub cache: Vec<(MonoKey, Id<ProcDef>)>,
}

impl MonoCtx {
    pub fn new() -> Self {
        Self { cache: Vec::new() }
    }

    pub fn insert(&mut self, key: MonoKey, id: Id<ProcDef>) {
        self.cache.push((key, id));
    }

    pub fn lookup(&self, key: &MonoKey) -> Option<Id<ProcDef>> {
        self.cache.iter().find(|(k, _)| k == key).map(|(_, id)| *id)
    }
}

pub type Substs = [(MonoKey, Id<ProcDef>)];

// What's missing:
// 1) specialization of the proc body works but we don't actually save it in the proc storage
// 2) we need to create an Id for it
// 3) add it to the HirProgram storage
// 4) create a ProcDef (clone and modify original) in the DefStore
// 5) lookup MonoKey in the cache so we don't do duplicate work
// 6) create substitute_proc_* functions that handle the substitution of the calls with the specialized version
pub fn apply(program: &mut HirProgram, ctx: &mut MonoCtx) -> bool {
    specialize(program, ctx)
}

fn specialize(program: &mut HirProgram, ctx: &mut MonoCtx) -> bool {
    // 1) compute all keys that can be used for specialization
    let mut keys = Vec::new();
    program.proc_bodies.iter_mut().for_each(|proc| {
        block_compute_keys(&proc.body, ctx, &mut keys);
    });

    // 2) specialize the proc bodies using the computed keys
    let substs = keys
        .into_iter()
        .map(|key| {
            if let Some(id) = ctx.lookup(&key) {
                return (key, id);
            }

            let proc = program
                .proc_bodies
                .get(key.0)
                .expect("proc not found, internal error");

            // get def
            let def = program.store.proc(key.0);

            let name = interner::intern(format!("{}<{}>", interner::resolve(def.name), key.hash()));
            let ret = def.ret;
            let kind = def.kind;

            // clone the body and create new def
            let mut specialized = proc.clone();
            let specialized_def = ProcDef {
                kind,
                name,
                params: SmolVec::new(),
                param_ids: SmolVec::new(),
                ret,
            };

            // specialize the body of the proc
            specialize_proc(&mut specialized, ctx, &key.1);

            // insert the specialized procs definition
            let specialized_id = program.store.insert_proc(specialized_def);
            // insert the specialized proc body
            program.proc_bodies.insert(specialized_id, specialized);

            // insert in the cache
            ctx.insert(key.clone(), specialized_id);

            (key, specialized_id)
        })
        .collect::<Vec<_>>();

    let mut changed = false;

    // 3) substitute calls in the program with the specialized procs
    program.proc_bodies.iter_mut().for_each(|proc| {
        block_subst_calls(&mut proc.body, &substs, &mut changed);
    });
    changed
}

fn block_compute_keys(block: &HirBlock, ctx: &mut MonoCtx, keys: &mut Vec<MonoKey>) {
    block.stmts.iter().for_each(|stmt| {
        stmt_compute_keys(&block.exprs, stmt, ctx, keys);
    });
}

fn stmt_compute_keys(
    exprs: &IdVec<HirExpr>,
    stmt: &HirStmt,
    ctx: &mut MonoCtx,
    keys: &mut Vec<MonoKey>,
) {
    match stmt {
        HirStmt::Block(block) => block_compute_keys(block, ctx, keys),
        HirStmt::Expr(id)
        | HirStmt::Binding { value: id, .. }
        | HirStmt::Launch { call: id }
        | HirStmt::Fork { call: id } => {
            expr_compute_keys(exprs, *id, ctx, keys);
        }
        HirStmt::Send { loco, call } => {
            expr_compute_keys(exprs, *loco, ctx, keys);
            expr_compute_keys(exprs, *call, ctx, keys);
        }
    }
}

fn expr_compute_keys(
    exprs: &IdVec<HirExpr>,
    id: Id<HirExpr>,
    ctx: &mut MonoCtx,
    keys: &mut Vec<MonoKey>,
) {
    exprs.for_children(id, |exprs, id| expr_compute_keys(exprs, id, ctx, keys));

    if let HirExprKind::Call { callee, args } = &exprs.get(&id).kind {
        let callee = *callee;
        let args = args
            .iter()
            .map(|arg| match &exprs.get(arg).kind {
                HirExprKind::Const(value) => Some(value.clone()),
                _ => None,
            })
            .collect::<Option<Arc<_>>>();
        if let Some(args) = args {
            keys.push(MonoKey(callee, args));
        }
    }
}

type BindMap<'a> = Vec<(Id<BindDef>, &'a Value)>;

fn specialize_proc(proc: &mut HirProc, ctx: &mut MonoCtx, args: &[Value]) {
    let mut env = proc
        .params
        .iter()
        .copied()
        .zip(args.iter())
        .collect::<Vec<_>>();
    block_subst_binds(&mut proc.body, &mut env);
    proc.params.clear();
}

fn block_subst_binds(block: &mut HirBlock, env: &mut BindMap) {
    block
        .stmts
        .iter_mut()
        .for_each(|stmt| stmt_subst_binds(&mut block.exprs, stmt, env));
}

fn stmt_subst_binds(exprs: &mut IdVec<HirExpr>, stmt: &mut HirStmt, env: &mut BindMap) {
    match stmt {
        HirStmt::Expr(id)
        | HirStmt::Binding { value: id, .. }
        | HirStmt::Launch { call: id }
        | HirStmt::Fork { call: id } => {
            expr_subst_binds(exprs, *id, env);
        }
        HirStmt::Block(hir_block) => block_subst_binds(hir_block, env),
        HirStmt::Send { loco, call } => {
            expr_subst_binds(exprs, *loco, env);
            expr_subst_binds(exprs, *call, env);
        }
    }
}

fn expr_subst_binds(exprs: &mut IdVec<HirExpr>, id: Id<HirExpr>, env: &mut BindMap) {
    exprs.for_children_mut(id, |exprs, id| expr_subst_binds(exprs, id, env));

    let expr = exprs.get_mut(&id);
    match &mut expr.kind {
        HirExprKind::BindRef { id, .. } => {
            if let Some(value) = env.iter().find(|(it, _)| it == id).map(|(_, value)| value) {
                expr.kind = HirExprKind::Const((*value).clone());
            }
        }
        HirExprKind::Block(block) => block_subst_binds(block, env),
        _ => {}
    }
}

fn block_subst_calls(block: &mut HirBlock, substs: &Substs, changed: &mut bool) {
    block
        .stmts
        .iter_mut()
        .for_each(|stmt| stmt_subst_calls(&mut block.exprs, stmt, substs, changed));
}

fn stmt_subst_calls(
    exprs: &mut IdVec<HirExpr>,
    stmt: &mut HirStmt,
    substs: &Substs,
    changed: &mut bool,
) {
    match stmt {
        HirStmt::Expr(id)
        | HirStmt::Binding { value: id, .. }
        | HirStmt::Launch { call: id }
        | HirStmt::Fork { call: id } => expr_subst_calls(exprs, *id, substs, changed),
        HirStmt::Block(block) => block_subst_calls(block, substs, changed),
        HirStmt::Send { loco, call } => {
            expr_subst_calls(exprs, *loco, substs, changed);
            expr_subst_calls(exprs, *call, substs, changed);
        }
    }
}

fn expr_subst_calls(
    exprs: &mut IdVec<HirExpr>,
    id: Id<HirExpr>,
    substs: &Substs,
    changed: &mut bool,
) {
    exprs.for_children_mut(id, |exprs, id| expr_subst_calls(exprs, id, substs, changed));

    let expr = exprs.get_mut(&id);
    match &mut expr.kind {
        HirExprKind::Call { callee, args } => {
            let args = args.clone();
            let callee = *callee;
            if let Some(specialized) = find_specialization(exprs, substs, callee, &args) {
                exprs.get_mut(&id).kind = HirExprKind::Call {
                    callee: specialized,
                    args: Arc::new([]),
                };
                *changed = true;
            }
        }
        HirExprKind::Block(block) => block_subst_calls(block, substs, changed),
        _ => {}
    }
}

fn find_specialization(
    exprs: &IdVec<HirExpr>,
    substs: &Substs,
    callee: Id<ProcDef>,
    args: &[Id<HirExpr>],
) -> Option<Id<ProcDef>> {
    substs
        .iter()
        .find_map(|(key, specialized)| {
            if key.0 != callee {
                return None;
            }

            if key.1.len() != args.len() {
                return None;
            }

            if !key.1.iter().zip(args).all(|(key_value, call_arg)| {
                match &exprs.get(call_arg).kind {
                    HirExprKind::Const(value) => value == key_value,
                    _ => false,
                }
            }) {
                return None;
            }

            Some(specialized)
        })
        .copied()
}

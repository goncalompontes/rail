//! Monomorphization specialization pass — creates specialized versions of generic procedures.
use std::sync::Arc;

use smolvec::SmolVec;

use crate::shared::interner;
use crate::{
    core::id::Id,
    core::id_map::IdMap,
    core::id_vec::IdVec,
    semantic::ir::program::{HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt},
    semantic::ir::ty::{BindDef, ProcDef},
    semantic::ir::value::{InitBody, Value},
};

use super::walk::{WalkItem, walk_block, walk_block_mut};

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
                Value::UnallocatedPin => {}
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

pub fn apply(program: &mut HirProgram, ctx: &mut MonoCtx) -> bool {
    specialize(program, ctx)
}

fn specialize(program: &mut HirProgram, ctx: &mut MonoCtx) -> bool {
    // 1) compute all keys that can be used for specialization
    let mut keys = Vec::new();
    let init_bodies = &program.init_bodies;
    program.proc_bodies.iter_mut().for_each(|proc| {
        block_compute_keys(&proc.body, init_bodies, ctx, &mut keys);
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
    let init_bodies = &program.init_bodies;
    program.proc_bodies.iter_mut().for_each(|proc| {
        block_subst_calls(&mut proc.body, init_bodies, &substs, &mut changed);
    });
    changed
}

fn block_compute_keys(
    block: &HirBlock,
    init_bodies: &IdMap<BindDef, InitBody>,
    ctx: &mut MonoCtx,
    keys: &mut Vec<MonoKey>,
) {
    walk_block(block, &mut |exprs, item| match item {
        WalkItem::Stmt(stmt) => match stmt {
            HirStmt::Expr(id)
            | HirStmt::Binding { value: id, .. }
            | HirStmt::Launch { call: id }
            | HirStmt::Fork { call: id } => expr_compute_keys(exprs, *id, init_bodies, ctx, keys),
            HirStmt::Send { loco, call } => {
                expr_compute_keys(exprs, *loco, init_bodies, ctx, keys);
                expr_compute_keys(exprs, *call, init_bodies, ctx, keys);
            }
            HirStmt::Block(_) => unreachable!("walk_block recurses into Block itself"),
        },
        WalkItem::Terminator(id) => expr_compute_keys(exprs, id, init_bodies, ctx, keys),
    });
}

/// Resolve a call argument expr to a compile-time-known `Value` usable as a
/// specialization key: either a literal `Const`, or a `BindRef` to a
/// top-level device declaration (device identity is static, so it's just as
/// specializable as a literal — this is what lets calls with device-typed
/// arguments, e.g. `launch`/`fork`/`send` targets or `proc f(l: loco)`, get
/// specialized instead of silently resolving to a bogus default device id).
fn resolve_key_value(
    exprs: &IdVec<HirExpr>,
    id: Id<HirExpr>,
    init_bodies: &IdMap<BindDef, InitBody>,
) -> Option<Value> {
    match &exprs.get(&id).kind {
        HirExprKind::Const(value) => Some(value.clone()),
        HirExprKind::BindRef { id: bind_id, .. } => {
            let body = init_bodies.get(*bind_id)?;
            match &body.exprs.get(&body.root).kind {
                HirExprKind::Const(value @ Value::Device { .. }) => Some(value.clone()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn expr_compute_keys(
    exprs: &IdVec<HirExpr>,
    id: Id<HirExpr>,
    init_bodies: &IdMap<BindDef, InitBody>,
    ctx: &mut MonoCtx,
    keys: &mut Vec<MonoKey>,
) {
    exprs.for_children(id, |exprs, id| {
        expr_compute_keys(exprs, id, init_bodies, ctx, keys)
    });

    if let HirExprKind::Call { callee, args } = &exprs.get(&id).kind {
        // A zero-arg call has nothing to specialize on — and critically,
        // a call's args are cleared to `[]` once it's rewritten to target
        // an already-specialized proc (see `expr_subst_calls`). Without
        // this guard, that rewritten zero-arg call would itself look like
        // a trivially-resolvable specialization target on the *next* pass,
        // producing a fresh specialized proc every iteration forever —
        // never converging.
        if args.is_empty() {
            return;
        }
        let callee = *callee;
        let args = args
            .iter()
            .map(|arg| resolve_key_value(exprs, *arg, init_bodies))
            .collect::<Option<Arc<_>>>();
        if let Some(args) = args {
            keys.push(MonoKey(callee, args));
        }
    }
}

type BindMap<'a> = Vec<(Id<BindDef>, &'a Value)>;

fn specialize_proc(proc: &mut HirProc, _ctx: &mut MonoCtx, args: &[Value]) {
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
    walk_block_mut(block, &mut |exprs, item| match item {
        WalkItem::Stmt(stmt) => match stmt {
            HirStmt::Expr(id)
            | HirStmt::Binding { value: id, .. }
            | HirStmt::Launch { call: id }
            | HirStmt::Fork { call: id } => expr_subst_binds(exprs, *id, env),
            HirStmt::Send { loco, call } => {
                expr_subst_binds(exprs, *loco, env);
                expr_subst_binds(exprs, *call, env);
            }
            HirStmt::Block(_) => unreachable!("walk_block_mut recurses into Block itself"),
        },
        WalkItem::Terminator(id) => expr_subst_binds(exprs, id, env),
    });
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

fn block_subst_calls(
    block: &mut HirBlock,
    init_bodies: &IdMap<BindDef, InitBody>,
    substs: &Substs,
    changed: &mut bool,
) {
    walk_block_mut(block, &mut |exprs, item| match item {
        WalkItem::Stmt(stmt) => match stmt {
            HirStmt::Expr(id)
            | HirStmt::Binding { value: id, .. }
            | HirStmt::Launch { call: id }
            | HirStmt::Fork { call: id } => {
                expr_subst_calls(exprs, *id, init_bodies, substs, changed)
            }
            HirStmt::Send { loco, call } => {
                expr_subst_calls(exprs, *loco, init_bodies, substs, changed);
                expr_subst_calls(exprs, *call, init_bodies, substs, changed);
            }
            HirStmt::Block(_) => unreachable!("walk_block_mut recurses into Block itself"),
        },
        WalkItem::Terminator(id) => expr_subst_calls(exprs, id, init_bodies, substs, changed),
    });
}

fn expr_subst_calls(
    exprs: &mut IdVec<HirExpr>,
    id: Id<HirExpr>,
    init_bodies: &IdMap<BindDef, InitBody>,
    substs: &Substs,
    changed: &mut bool,
) {
    exprs.for_children_mut(id, |exprs, id| {
        expr_subst_calls(exprs, id, init_bodies, substs, changed)
    });

    let expr = exprs.get_mut(&id);
    match &mut expr.kind {
        HirExprKind::Call { callee, args } => {
            let args = args.clone();
            let callee = *callee;
            if let Some(specialized) =
                find_specialization(exprs, init_bodies, substs, callee, &args)
            {
                exprs.get_mut(&id).kind = HirExprKind::Call {
                    callee: specialized,
                    args: Arc::new([]),
                };
                *changed = true;
            }
        }
        HirExprKind::Block(block) => block_subst_calls(block, init_bodies, substs, changed),
        _ => {}
    }
}

fn find_specialization(
    exprs: &IdVec<HirExpr>,
    init_bodies: &IdMap<BindDef, InitBody>,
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
                resolve_key_value(exprs, *call_arg, init_bodies).as_ref() == Some(key_value)
            }) {
                return None;
            }

            Some(specialized)
        })
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semantic::check::store::DefStore;
    use crate::semantic::ir::program::HirTerminator;
    use crate::semantic::ir::ty::{DeviceDef, DeviceKind, Param, ProcKind, Ty};
    use crate::semantic::ir::value::IntrinsicCall;

    /// Two `loco` bindings passed to a proc taking a device-typed parameter
    /// must specialize into two distinct procs, each resolving its
    /// `LocoStop` intrinsic to its *own* device — not both silently
    /// defaulting to whichever device happened to lower first.
    #[test]
    fn device_typed_call_args_specialize_per_binding() {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Loco,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });

        // Two top-level `let a = new loco { addr: 3 }; let b = new loco { addr: 4 };`
        let make_init = |addr: i64| {
            let mut exprs = IdVec::new();
            let root = exprs.insert(HirExpr {
                kind: HirExprKind::Const(Value::Device {
                    def: device_id,
                    fields: vec![Value::Int(addr)].into(),
                }),
                ty: Ty::Device(device_id),
                span: crate::shared::span::dummy_span(0..0),
            });
            InitBody { exprs, root }
        };
        let bind_a = store.insert_bind(BindDef(Ty::Device(device_id)));
        let bind_b = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_a, make_init(3));
        init_bodies.insert(bind_b, make_init(4));

        // proc set_stop(l: loco) { l.stop(); }
        let param_bind = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut callee_exprs = IdVec::new();
        let param_ref = callee_exprs.insert(HirExpr {
            kind: HirExprKind::BindRef {
                name: interner::intern("l"),
                id: param_bind,
            },
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let stop_call = callee_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::LocoStop { device: param_ref }),
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let callee_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: interner::intern("set_stop"),
            params: vec![Param(interner::intern("l"), Ty::Device(device_id))]
                .into_iter()
                .collect(),
            param_ids: vec![param_bind].into_iter().collect(),
            ret: Some(Ty::Unit),
        });
        let callee_body = HirProc {
            kind: ProcKind::Proc,
            params: vec![param_bind].into_iter().collect(),
            body: HirBlock {
                exprs: callee_exprs,
                stmts: vec![HirStmt::Expr(stop_call)],
                terminator: HirTerminator::Unit,
            },
        };

        // proc main() { set_stop(a); set_stop(b); }
        let mut main_exprs = IdVec::new();
        let a_ref = main_exprs.insert(HirExpr {
            kind: HirExprKind::BindRef {
                name: interner::intern("a"),
                id: bind_a,
            },
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let b_ref = main_exprs.insert(HirExpr {
            kind: HirExprKind::BindRef {
                name: interner::intern("b"),
                id: bind_b,
            },
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let call_a = main_exprs.insert(HirExpr {
            kind: HirExprKind::Call {
                callee: callee_id,
                args: Arc::new([a_ref]),
            },
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let call_b = main_exprs.insert(HirExpr {
            kind: HirExprKind::Call {
                callee: callee_id,
                args: Arc::new([b_ref]),
            },
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let main_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: interner::intern("main"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });

        let mut proc_bodies = IdMap::new();
        proc_bodies.insert(callee_id, callee_body);
        proc_bodies.insert(
            main_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: HirBlock {
                    exprs: main_exprs,
                    stmts: vec![HirStmt::Expr(call_a), HirStmt::Expr(call_b)],
                    terminator: HirTerminator::Unit,
                },
            },
        );

        let mut program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };
        let mut ctx = MonoCtx::new();
        let changed = apply(&mut program, &mut ctx);
        assert!(changed, "expected specialize to rewrite device-arg calls");

        // main's two calls should now target two *distinct* specialized procs.
        let main_body = program.proc_bodies.get(main_id).unwrap();
        let specialized_ids: Vec<Id<ProcDef>> = main_body
            .body
            .stmts
            .iter()
            .map(|stmt| match stmt {
                HirStmt::Expr(id) => match &main_body.body.exprs.get(id).kind {
                    HirExprKind::Call { callee, .. } => *callee,
                    other => panic!("expected Call, got {:?}", other),
                },
                other => panic!("expected Expr stmt, got {:?}", other),
            })
            .collect();
        assert_eq!(specialized_ids.len(), 2);
        assert_ne!(
            specialized_ids[0], specialized_ids[1],
            "the two device args must specialize to two different procs"
        );
        assert_ne!(
            specialized_ids[0], callee_id,
            "call should be rewritten away from the generic proc"
        );

        // Each specialized proc's LocoStop device arg must resolve to its
        // own device's address (3 or 4), not fall back to a bogus default.
        let addr_of = |proc_id: Id<ProcDef>| -> i64 {
            let body = program.proc_bodies.get(proc_id).unwrap();
            match &body.body.stmts[0] {
                HirStmt::Expr(id) => match &body.body.exprs.get(id).kind {
                    HirExprKind::IntrinsicCall(IntrinsicCall::LocoStop { device }) => {
                        match &body.body.exprs.get(device).kind {
                            HirExprKind::Const(Value::Device { fields, .. }) => match fields[0] {
                                Value::Int(n) => n,
                                ref other => panic!("expected Int field, got {:?}", other),
                            },
                            other => panic!(
                                "expected device to resolve to Const(Device), got {:?}",
                                other
                            ),
                        }
                    }
                    other => panic!("expected LocoStop, got {:?}", other),
                },
                other => panic!("expected Expr stmt, got {:?}", other),
            }
        };
        let addrs: Vec<i64> = specialized_ids.iter().map(|id| addr_of(*id)).collect();
        assert!(
            addrs.contains(&3) && addrs.contains(&4),
            "expected specialized procs to resolve addresses 3 and 4, got {:?}",
            addrs
        );
    }
}

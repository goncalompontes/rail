//! Name resolution — resolves identifiers to their definitions using RibStacks.
use std::collections::HashMap;

use crate::parser::ast::{
    self, BindingKind, CompositeItem, Expr, ExprKind, FieldValue, InitKind, PathIdent,
    ProgramItem, Stmt,
};
use crate::shared::diagnostic::Diagnostic;
use crate::shared::interner;
use crate::parser::NodeId;
use crate::semantic::check::module_tree::{FileModule, ModuleId, ModuleKind};
use crate::semantic::check::rib::RibStack;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::semantic::ir::ty::{BindDef, BindId, DeviceDef, Param, ProcDef, Ty};
use crate::semantic::check::store::DefStore;
use smolvec::SmolVec;

pub struct Resolve<'a> {
    bindings: RibStack<BindId>,
    root_id: ModuleId<'a>,
    /// The `DeviceKind::ImplicitLoco` device `register_builtins` already
    /// allocated — used to type the synthetic `loco` binding `inject_loco`
    /// gives every proc/route/automation/startup/event-handler body.
    implicit_loco: Id<DeviceDef>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> Resolve<'a> {
    pub fn resolve<'prog>(
        modules: &mut IdVec<ModuleKind<'prog>>,
        store: &mut DefStore,
        root_id: ModuleId<'prog>,
        implicit_loco: Id<DeviceDef>,
        diags: &'a mut Vec<Diagnostic>,
    ) {
        let module_ids: Vec<ModuleId<'prog>> = modules.ids().collect();

        let mut this = Resolve {
            bindings: RibStack::default(),
            root_id,
            implicit_loco,
            diags,
        };

        for &id in &module_ids {
            let mut binds = HashMap::new();
            let mut proc_refs = HashMap::new();
            {
                let ModuleKind::File(module) = &modules[id] else {
                    continue;
                };
                this.bindings.push_rib();

                // Pre-allocate top-level `let` bindings before walking any
                // item, so a proc defined earlier in the file can still
                // reference a `let` declared later — mirrors the two-phase
                // declare/define treatment procs/composites already get.
                let mut pre_allocated: HashMap<NodeId, BindId> = HashMap::new();
                for item in module.program.items {
                    if let ProgramItem::Binding(def) = item {
                        let id = store.allocate_bind();
                        this.bindings.insert(def.name, id);
                        pre_allocated.insert(def.name.id, id);
                    }
                }

                for item in module.program.items {
                    match item {
                        ProgramItem::Proc(def) => {
                            this.walk_proc(store, module, modules, &mut binds, &mut proc_refs, def)
                        }
                        ProgramItem::Composite(def) => {
                            this.walk_comp(store, module, modules, &mut binds, &mut proc_refs, def)
                        }
                        ProgramItem::Binding(def) => {
                            this.walk_bind(store, module, modules, &mut binds, &mut proc_refs, def, &pre_allocated)
                        }
                        ProgramItem::Route(def) => {
                            this.walk_body_with_loco(
                                store, module, modules, &mut binds, &mut proc_refs, def.body,
                            )
                        }
                        ProgramItem::Automation(def) => {
                            this.walk_body_with_loco(
                                store, module, modules, &mut binds, &mut proc_refs, def.body,
                            )
                        }
                        ProgramItem::Startup(block) => {
                            this.walk_body_with_loco(
                                store, module, modules, &mut binds, &mut proc_refs, block,
                            )
                        }
                        ProgramItem::EventHandler(decl) => {
                            this.walk_expr(store, module, modules, &mut binds, &mut proc_refs, &decl.condition);
                            this.walk_body_with_loco(
                                store, module, modules, &mut binds, &mut proc_refs, decl.body,
                            )
                        }
                        _ => {}
                    }
                }

                this.bindings.pop_rib();
            }

            // Phase 2: copy resolved data into the module
            let ModuleKind::File(module) = modules.get_mut(&id) else {
                continue;
            };
            module.binds = binds;
            module.proc_refs = proc_refs;
        }
    }

    fn inject_loco(&mut self, store: &mut DefStore) {
        let loco_name = interner::intern("loco");
        let loco_id = store.allocate_bind();
        store.define_bind(&loco_id, BindDef(Ty::Device(self.implicit_loco)));
        self.bindings.insert_synthetic(loco_name, loco_id);
    }

    fn walk_body_with_loco<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        body: &ast::Block<'prog>,
    ) {
        self.bindings.push_rib();
        self.inject_loco(store);
        self.walk_block(store, module, modules, binds, proc_refs, body);
        self.bindings.pop_rib();
    }

    fn walk_proc<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        def: &ast::ProcDef<'prog>,
    ) {
        self.bindings.push_rib();
        self.inject_loco(store);
        let proc_id = *module
            .namespace
            .lookup_proc(*def.name)
            .expect("internal error: proc declared but missing from namespace");
        let proc = store.proc(proc_id);
        let mut param_ids: SmolVec<BindId> = SmolVec::new();
        for (ast_param, Param(_name, _ty)) in def.params.iter().zip(proc.params.clone().iter()) {
            let id = store.allocate_bind();
            self.bindings.insert(*&ast_param.name, id);
            binds.insert(ast_param.name.id, id);
            param_ids.push(id);
        }
        store.proc_mut(proc_id).param_ids = param_ids;
        self.walk_block(store, module, modules, binds, proc_refs, def.body);
        self.bindings.pop_rib();
    }

    fn walk_comp<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        def: &ast::CompositeDef<'prog>,
    ) {
        for item in def.items {
            if let CompositeItem::Proc(method) = item {
                self.walk_proc(store, module, modules, binds, proc_refs, method);
            }
        }
    }

    fn walk_bind<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        def: &ast::BindingDecl<'prog>,
        pre_allocated: &HashMap<NodeId, BindId>,
    ) {
        match &def.value {
            BindingKind::Const(expr) => self.walk_expr(store, module, modules, binds, proc_refs, expr),
            BindingKind::Init(init_expr) => {
                self.walk_init_expr(store, module, modules, binds, proc_refs, init_expr)
            }
        }
        let id = *pre_allocated
            .get(&def.name.id)
            .expect("top-level binding should have been pre-allocated for forward visibility");
        binds.insert(def.name.id, id);
    }

    fn walk_init_expr<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        init_expr: &ast::InitExpr<'prog>,
    ) {
        match init_expr.kind {
            InitKind::Named(fields) => {
                for field in fields {
                    match &field.value {
                        FieldValue::Ref(ident) => {
                            if let Some(&(bind_id, _)) = self.bindings.lookup(ident.name) {
                                binds.insert(ident.id, bind_id);
                            }
                        }
                        FieldValue::Inline(init_expr) => {
                            self.walk_init_expr(store, module, modules, binds, proc_refs, init_expr);
                        }
                        FieldValue::Expr(sub_expr) => {
                            self.walk_expr(store, module, modules, binds, proc_refs, sub_expr);
                        }
                    }
                }
            }
        }
    }

    fn walk_block<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        body: &ast::Block<'prog>,
    ) {
        self.bindings.push_rib();
        for stmt in body.stmts {
            self.walk_stmt(store, module, modules, binds, proc_refs, stmt);
        }
        if let Some(tail) = &body.tail {
            self.walk_expr(store, module, modules, binds, proc_refs, tail);
        }
        self.bindings.pop_rib();
    }

    fn walk_stmt<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        stmt: &Stmt<'prog>,
    ) {
        match stmt {
            Stmt::Expr(expr) => self.walk_expr(store, module, modules, binds, proc_refs, expr),
            Stmt::Block(block) => self.walk_block(store, module, modules, binds, proc_refs, block),
            Stmt::Binding { name, value, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, value);
                let id = store.allocate_bind();
                self.bindings.insert(*name, id);
                binds.insert(name.id, id);
            }
            Stmt::Launch { call, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, &call);
            }
            Stmt::Fork { call, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, &call);
            }
            Stmt::Send { loco, call, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, &loco);
                self.walk_expr(store, module, modules, binds, proc_refs, &call);
            }
        }
    }

    fn walk_expr<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        expr: &Expr<'prog>,
    ) {
        match &expr.kind {
            ExprKind::Path(path) => self.resolve_path(module, modules, binds, proc_refs, expr.id, path),
            ExprKind::Block(block) => self.walk_block(store, module, modules, binds, proc_refs, block),
            ExprKind::Field { receiver, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, receiver)
            }
            ExprKind::Call { callee, args } => {
                self.walk_expr(store, module, modules, binds, proc_refs, callee);
                for arg in *args {
                    self.walk_expr(store, module, modules, binds, proc_refs, arg);
                }
            }
            ExprKind::MethodCall { proc, method: _, args } => {
                self.walk_expr(store, module, modules, binds, proc_refs, proc);
                for arg in *args {
                    self.walk_expr(store, module, modules, binds, proc_refs, arg);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, lhs);
                self.walk_expr(store, module, modules, binds, proc_refs, rhs);
            }
            ExprKind::Unary { expr, .. } => {
                self.walk_expr(store, module, modules, binds, proc_refs, expr);
            }
            ExprKind::If { cond, then, else_ } => {
                self.walk_expr(store, module, modules, binds, proc_refs, cond);
                self.walk_expr(store, module, modules, binds, proc_refs, then);
                if let Some(else_) = else_ {
                    self.walk_expr(store, module, modules, binds, proc_refs, else_);
                }
            }
            ExprKind::Paren(expr) => self.walk_expr(store, module, modules, binds, proc_refs, expr),
            ExprKind::Lit(_) => {}
        }
    }

    fn resolve_path<'prog>(
        &mut self,
        module: &'prog FileModule<'prog>,
        modules: &IdVec<ModuleKind<'prog>>,
        binds: &mut HashMap<NodeId, BindId>,
        proc_refs: &mut HashMap<NodeId, Id<ProcDef>>,
        expr_id: NodeId,
        path: &PathIdent<'prog>,
    ) {
        // 1. Check local variable bindings (rib stack) — only for
        // single-segment paths. A qualified path (`helper::bar`) must
        // never be shadowed by a same-named local (param/let/the implicit
        // `loco` binding); it always needs step 2's namespace resolution.
        if path.segments.len() == 1 {
            if let Some(&(bind_id, _)) = self.bindings.lookup(path.segments[0].name) {
                binds.insert(expr_id, bind_id);
                return;
            }
        }

        // 2. Check namespace (local procs, imports, multi-segment paths)
        if let Some(proc_id) = module
            .namespace
            .resolve_proc(path, modules, self.root_id)
        {
            proc_refs.insert(expr_id, proc_id);
            return;
        }

        // 3. Not found anywhere
        let name_str = interner::resolve(path.segments[0].name);
        self.diags.push(Diagnostic {
            span: Some(path.span),
            message: format!("cannot find `{name_str}` in this scope"),
            notes: vec![],
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::error::CompileErrorKind;
    use crate::semantic::check::typechecker::TypeChecker;
    use crate::semantic::env::Env;
    use bumpalo::Bump;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static TEST_DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

    struct TestDir {
        path: std::path::PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let n = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("rail_resolve_{n}"));
            std::fs::create_dir_all(&path)
                .unwrap_or_else(|e| panic!("failed to create temp dir {path:?}: {e}"));
            Self { path }
        }

        fn write_file(&self, name: &str, source: &str) {
            let file = self.path.join(name);
            std::fs::write(&file, source)
                .unwrap_or_else(|e| panic!("failed to write {file:?}: {e}"));
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    /// §2.11 regression: a qualified path (`helper::bar()`) must not be
    /// shadowed by a same-named local binding — it must still resolve
    /// through the namespace/import machinery, not collapse to the local.
    #[test]
    fn qualified_path_not_shadowed_by_same_named_local_binding() {
        let dir = TestDir::new();
        dir.write_file("helper.rail", "pub proc bar() {}\n");
        dir.write_file(
            "test.rail",
            "import helper::*\n\nproc f() {\n    let helper = 5;\n    helper::bar();\n}\n",
        );

        let arena = Bump::new();
        let mut env = Env::build(dir.path(), &arena).unwrap_or_else(|diags| {
            panic!("Env::build failed: {:?}", diags.iter().map(|d| &d.message).collect::<Vec<_>>());
        });
        let (errors, _snapshot) = TypeChecker::new(&mut env).check();
        assert!(
            errors.is_empty(),
            "expected helper::bar() to resolve through the namespace despite a local `helper: Int`, got: {errors:#?}"
        );
        assert!(
            !errors.iter().any(|e| matches!(e.kind, CompileErrorKind::NotCallable { .. })),
            "must not treat the qualified path as the local Int binding, got: {errors:#?}"
        );
    }

    /// §2.3 regression: a proc defined *before* a top-level `let` in the
    /// same file must still be able to reference it — top-level bindings
    /// need the same forward visibility procs/composites already have.
    #[test]
    fn top_level_binding_is_forward_visible() {
        let dir = TestDir::new();
        dir.write_file(
            "test.rail",
            "proc f() -> Int {\n    x\n}\n\nlet x = const 42\n",
        );

        let arena = Bump::new();
        let mut env = Env::build(dir.path(), &arena).unwrap_or_else(|diags| {
            panic!("Env::build failed: {:?}", diags.iter().map(|d| &d.message).collect::<Vec<_>>());
        });
        let (errors, _snapshot) = TypeChecker::new(&mut env).check();
        assert!(
            errors.is_empty(),
            "expected `x` to resolve despite being declared after `f`, got: {errors:#?}"
        );
    }
}

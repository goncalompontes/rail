//! Name resolution — resolves identifiers to their definitions using RibStacks.
use std::collections::HashMap;
use std::ops::Range;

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
use crate::semantic::ir::ty::{BindDef, BindId, Param, ProcDef, Ty};
use crate::semantic::check::store::DefStore;
use smolvec::SmolVec;

pub struct Resolve<'a> {
    bindings: RibStack<BindId>,
    root_id: ModuleId<'a>,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> Resolve<'a> {
    pub fn resolve<'prog>(
        modules: &mut IdVec<ModuleKind<'prog>>,
        store: &mut DefStore,
        root_id: ModuleId<'prog>,
        diags: &'a mut Vec<Diagnostic>,
    ) {
        let module_ids: Vec<ModuleId<'prog>> = modules.ids().collect();

        let mut this = Resolve {
            bindings: RibStack::default(),
            root_id,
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

                for item in module.program.items {
                    match item {
                        ProgramItem::Proc(def) => {
                            this.walk_proc(store, module, modules, &mut binds, &mut proc_refs, def)
                        }
                        ProgramItem::Composite(def) => {
                            this.walk_comp(store, module, modules, &mut binds, &mut proc_refs, def)
                        }
                        ProgramItem::Binding(def) => {
                            this.walk_bind(store, module, modules, &mut binds, &mut proc_refs, def)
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
        store.define_bind(&loco_id, BindDef(Ty::Unit));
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
    ) {
        match &def.value {
            BindingKind::Const(expr) => self.walk_expr(store, module, modules, binds, proc_refs, expr),
            BindingKind::Init(init_expr) => {
                self.walk_init_expr(store, module, modules, binds, proc_refs, init_expr)
            }
        }
        let id = store.allocate_bind();
        self.bindings.insert(*&def.name, id);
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
            InitKind::Positional(fields) => {
                for field in fields {
                    self.walk_expr(store, module, modules, binds, proc_refs, field);
                }
            }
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
        // 1. Check local variable bindings (rib stack)
        if let Some(&(bind_id, _)) = self.bindings.lookup(path.segments[0].name) {
            binds.insert(expr_id, bind_id);
            return;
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
            span: Range {
                start: path.span.start,
                end: path.span.end,
            },
            message: format!("cannot find `{name_str}` in this scope"),
            notes: vec![],
        });
    }
}

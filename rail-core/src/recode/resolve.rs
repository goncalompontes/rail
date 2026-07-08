use crate::ast::{
    self, BindingKind, CompositeItem, Expr, ExprKind, FieldValue, InitKind, Ident, PathIdent,
    ProgramItem, Stmt,
};
use crate::parser::NodeId;
use crate::recode::module_tree::{FileModule, ModuleKind};
use crate::recode::store::DefStore;

use crate::recode::id_vec::IdVec;
use crate::recode::rib::RibStack;
use crate::recode::ty::{BindDef, BindId, Param};

#[allow(dead_code)]
pub struct Resolve {
    bindings: RibStack<BindId>,
}

// Name resolution is done in a two stage approach
// 1. Walk every module, get all type definitions and assign them an Id
// 2. Walk every module and resolve everything into actual definitions, assigning them actual definitions
impl Resolve {
    pub fn resolve<'prog>(modules: &mut IdVec<ModuleKind<'prog>>, store: &mut DefStore) {
        let mut this = Resolve {
            bindings: RibStack::default(),
        };

        for (_, module) in modules.iter_mut() {
            let ModuleKind::File(module) = module else {
                continue;
            };
            this.bindings.push_rib();

            for item in module.program.items {
                match item {
                    ProgramItem::Proc(proc_def) => this.walk_proc(store, module, proc_def),
                    ProgramItem::Composite(composite_def) => {
                        this.walk_comp(store, module, composite_def)
                    }
                    ProgramItem::Binding(binding_decl) => {
                        this.walk_bind(store, module, binding_decl)
                    }
                    ProgramItem::Route(def) => {
                        this.walk_route_or_auto(store, module, def.body)
                    }
                    ProgramItem::Automation(def) => {
                        this.walk_route_or_auto(store, module, def.body)
                    }
                    ProgramItem::Startup(block) => {
                        this.walk_block(store, module, block)
                    }
                    _ => {}
                }
            }

            this.bindings.pop_rib();
        }
    }

    fn walk_proc<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        def: &ast::ProcDef<'prog>,
    ) {
        self.bindings.push_rib();
        let proc = store.proc(*module.namespace.lookup_proc(*def.name).unwrap());
        for (ast_param, Param(name, ty)) in def.params.iter().zip(proc.params.clone().iter()) {
            let id = store.insert_bind(BindDef(*ty));
            self.bindings.insert(*&ast_param.name, id);
            module.binds.insert(ast_param.name.id, id);
        }
        self.walk_block(store, module, def.body);
        self.bindings.pop_rib();
    }

    fn walk_route_or_auto<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        body: &ast::Block<'prog>,
    ) {
        self.bindings.push_rib();
        // inject `loco` binding as a placeholder (will be Ty::Loco later)
        let loco_id = store.allocate_bind();
        store.define_bind(&loco_id, crate::recode::ty::BindDef(crate::recode::ty::Ty::Unit));
        // Create a synthetic Ident for the implicit `loco` binding
        let loco_ident = Ident {
            name: crate::interner::intern("loco"),
            span: (0..0).into(),
            id: crate::parser::NodeId::from_u32(0),
        };
        self.bindings.insert(loco_ident, loco_id);
        self.walk_block(store, module, body);
        self.bindings.pop_rib();
    }

    fn walk_comp<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        def: &ast::CompositeDef<'prog>,
    ) {
        for item in def.items {
            if let CompositeItem::Proc(method) = item {
                self.walk_proc(store, module, method);
            }
        }
    }

    fn walk_bind<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        def: &ast::BindingDecl<'prog>,
    ) {
        match &def.value {
            BindingKind::Const(expr) => self.walk_expr(store, module, expr),
            BindingKind::Init(init_expr) => self.walk_init_expr(store, module, init_expr),
        }
        let id = store.allocate_bind();
        // Spur -> BindId
        self.bindings.insert(*&def.name, id);
        // NodeId -> BindId
        module.binds.insert(def.name.id, id);
    }

    fn walk_init_expr<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        init_expr: &ast::InitExpr<'prog>,
    ) {
        match init_expr.kind {
            InitKind::Positional(fields) => {
                for field in fields {
                    self.walk_expr(store, module, field);
                }
            }
            InitKind::Named(fields) => {
                for field in fields {
                    match &field.value {
                        FieldValue::Ref(ident) => {
                            if let Some(&(bind_id, _)) = self.bindings.lookup(ident.name) {
                                module.binds.insert(ident.id, bind_id);
                            }
                        }
                        FieldValue::Inline(init_expr) => {
                            self.walk_init_expr(store, module, init_expr);
                        }
                    }
                }
            }
        }
    }

    fn walk_block<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        body: &ast::Block<'prog>,
    ) {
        self.bindings.push_rib();
        for stmt in body.stmts {
            self.walk_stmt(store, module, stmt);
        }
        self.bindings.pop_rib();
    }

    fn walk_stmt<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        stmt: &Stmt<'prog>,
    ) {
        match stmt {
            Stmt::Expr(expr) => self.walk_expr(store, module, expr),
            Stmt::Block(block) => self.walk_block(store, module, block),
            Stmt::Binding { name, value, span } => {
                // we walk the value first so there aren't any recursive bindings
                self.walk_expr(store, module, value);
                // allocate BindId
                let id = store.allocate_bind();
                // Spur -> BindId
                self.bindings.insert(*name, id);
                // NodeId -> BindId
                module.binds.insert(name.id, id);
            }
            Stmt::Launch { callee, args, .. } => {
                self.walk_expr(store, module, callee);
                for arg in *args {
                    self.walk_expr(store, module, arg);
                }
            }
            Stmt::Fork { callee, args, .. } => {
                self.walk_expr(store, module, callee);
                for arg in *args {
                    self.walk_expr(store, module, arg);
                }
            }
            Stmt::Send { loco, callee, args, .. } => {
                self.walk_expr(store, module, loco);
                self.walk_expr(store, module, callee);
                for arg in *args {
                    self.walk_expr(store, module, arg);
                }
            }
        }
    }

    fn walk_expr<'prog>(
        &mut self,
        store: &mut DefStore,
        module: &mut FileModule<'prog>,
        expr: &Expr<'prog>,
    ) {
        match &expr.kind {
            ExprKind::Path(path) => self.resolve_path(module, expr.id, path),
            ExprKind::Block(block) => self.walk_block(store, module, block),
            ExprKind::Field { receiver, name } => self.walk_expr(store, module, receiver),
            ExprKind::Call { callee, args } => {
                self.walk_expr(store, module, callee);
                for arg in *args {
                    self.walk_expr(store, module, arg);
                }
            }
            ExprKind::MethodCall { proc, method, args } => {
                self.walk_expr(store, module, proc);
                for arg in *args {
                    self.walk_expr(store, module, arg);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.walk_expr(store, module, lhs);
                self.walk_expr(store, module, rhs);
            }
            ExprKind::Unary { expr, .. } => {
                self.walk_expr(store, module, expr);
            }
            ExprKind::If { cond, then, else_ } => {
                self.walk_expr(store, module, cond);
                self.walk_expr(store, module, then);
                if let Some(else_) = else_ {
                    self.walk_expr(store, module, else_);
                }
            }
            ExprKind::Paren(expr) => self.walk_expr(store, module, expr),
            ExprKind::Lit(_) => {}
        }
    }

    fn resolve_path<'prog>(
        &mut self,
        module: &mut FileModule<'prog>,
        expr_id: NodeId,
        path: &PathIdent<'prog>,
    ) {
        if path.segments.len() == 1 {
            let name = path.segments[0].name;
            if let Some(&(bind_id, _)) = self.bindings.lookup(name) {
                module.binds.insert(expr_id, bind_id);
            }
        }
    }
}

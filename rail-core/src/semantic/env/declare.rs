//! Two-pass declare/define logic for the semantic environment.
//!
//! Pass 1 (`declare`) registers names (types, procs, routes, automations,
//! startup) in each module's namespace without storing bodies.
//! Pass 2 (`define`) resolves type annotations and stores the full
//! definitions (field lists, parameter types, return types) in `DefStore`.

use std::iter;

use lasso::Spur;
use smolvec::SmolVec;

use crate::{
    core::id::Id,
    parser::ast::{self, ProgramItem},
    semantic::check::module_tree::{FileModule, ModuleKind},
    semantic::ir::ty::{CompDef, Field, Param, ProcDef, ProcKind, Ty},
    shared::interner,
};

use super::{emit_span, Env, Diagnostics};

impl<'prog> Env<'prog> {
    // ── Pass 1: Declare ──────────────────────────────────

    pub(super) fn declare(&mut self, diags: &mut Diagnostics) {
        for (_, module) in self.modules.iter_mut() {
            let ModuleKind::File(module) = module else {
                continue;
            };

            for item in module.program.items {
                match item {
                    ProgramItem::Composite(def) => {
                        let name = def.name.name;
                        if module.namespace.lookup_type(name).is_some() {
                            emit_span(
                                diags,
                                def.name.span,
                                format!("duplicate composite `{}`", interner::resolve(name)),
                            );
                        } else {
                            let id = self.store.allocate_comp();
                            module.namespace.insert_type(name, Ty::Composite(id));
                        }
                    }
                    ProgramItem::Proc(def) => {
                        let name = def.name.name;
                        if module.namespace.lookup_proc(name).is_some() {
                            emit_span(
                                diags,
                                def.name.span,
                                format!("duplicate proc `{}`", interner::resolve(name)),
                            );
                        } else {
                            let id = self.store.allocate_proc();
                            module.namespace.insert_proc(name, id, def.public);
                        }
                    }
                    ProgramItem::Route(def) => {
                        let name = def.name.name;
                        if module.namespace.lookup_proc(name).is_some() {
                            emit_span(
                                diags,
                                def.name.span,
                                format!("duplicate proc `{}`", interner::resolve(name)),
                            );
                        } else {
                            let id = self.store.allocate_proc();
                            module
                                .namespace
                                .insert_proc(name, id, ast::Visibility::Public);
                        }
                    }
                    ProgramItem::Automation(def) => {
                        let name = def.name.name;
                        if module.namespace.lookup_proc(name).is_some() {
                            emit_span(
                                diags,
                                def.name.span,
                                format!("duplicate proc `{}`", interner::resolve(name)),
                            );
                        } else {
                            let id = self.store.allocate_proc();
                            module
                                .namespace
                                .insert_proc(name, id, ast::Visibility::Public);
                        }
                    }
                    ProgramItem::Startup(_) => {
                        let id = self.store.allocate_proc();
                        module.startup_proc = Some(id);
                    }
                    _ => {}
                }
            }
        }
    }

    // ── Pass 2: Define ───────────────────────────────────

    pub fn define(&mut self, diags: &mut Diagnostics) {
        for (_id, module) in self.modules.iter() {
            let ModuleKind::File(module) = module else {
                continue;
            };

            for item in module.program.items {
                match item {
                    ProgramItem::Proc(proc_def) => {
                        let (proc_id, proc_def) = self.define_proc(module, proc_def, diags);
                        self.store.define_proc(&proc_id, proc_def);
                    }
                    ProgramItem::Composite(composite_def) => {
                        let (comp_id, mut comp_def, methods) =
                            self.define_composite(module, composite_def, diags);
                        comp_def.methods = methods
                            .into_iter()
                            .map(|(name, def)| (name, self.store.insert_proc(def)))
                            .collect();
                        self.store.define_comp(&comp_id, comp_def);
                    }
                    ProgramItem::Route(def) => {
                        let (proc_id, proc_def) =
                            self.define_route_or_auto(module, &def.name, ProcKind::Route);
                        self.store.define_proc(&proc_id, proc_def);
                    }
                    ProgramItem::Automation(def) => {
                        let (proc_id, proc_def) =
                            self.define_route_or_auto(module, &def.name, ProcKind::Automation);
                        self.store.define_proc(&proc_id, proc_def);
                    }
                    ProgramItem::Startup(_) => {
                        if let Some(proc_id) = &module.startup_proc {
                            let proc_def = ProcDef {
                                kind: ProcKind::Proc,
                                name: interner::intern("__startup"),
                                params: SmolVec::new(),
                                param_ids: SmolVec::new(),
                                ret: None,
                            };
                            self.store.define_proc(proc_id, proc_def);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn define_composite(
        &self,
        module: &FileModule<'prog>,
        def: &ast::CompositeDef<'prog>,
        diags: &mut Diagnostics,
    ) -> (Id<CompDef>, CompDef, SmolVec<(Spur, ProcDef)>) {
        let composite_ty = module
            .namespace
            .lookup_type(*def.name)
            .expect("internal error: undeclared composite reached definition");
        let Ty::Composite(comp_id) = composite_ty else {
            panic!("internal error: composite's name mapped to non composite type");
        };

        let fields = def
            .fields
            .iter()
            .map(|field| {
                let ty = self.lookup_type_or_default(module, &field.ty.path, diags);
                Field(*field.name, ty)
            })
            .collect();

        let methods = def
            .items
            .iter()
            .filter_map(|item| {
                if let ast::CompositeItem::Proc(def) = item {
                    Some(def)
                } else {
                    None
                }
            })
            .map(|def| {
                let params = iter::once(Param(interner::intern("self"), composite_ty))
                    .chain(def.params.iter().map(|param| {
                        let ty = self.lookup_type_or_default(module, &param.ty.path, diags);
                        Param(*param.name, ty)
                    }))
                    .collect();
                let ret = def
                    .ret_ty
                    .as_ref()
                    .map(|ty| self.lookup_type_or_default(module, &ty.path, diags));
                (
                    *def.name,
                    ProcDef {
                        kind: ProcKind::Proc,
                        name: def.name.name,
                        params,
                        param_ids: SmolVec::new(),
                        ret,
                    },
                )
            })
            .collect();

        (
            comp_id,
            CompDef {
                fields,
                methods: SmolVec::new(),
            },
            methods,
        )
    }

    fn define_proc(
        &self,
        module: &FileModule<'prog>,
        def: &ast::ProcDef<'prog>,
        diags: &mut Diagnostics,
    ) -> (Id<ProcDef>, ProcDef) {
        let proc_id = module
            .namespace
            .lookup_proc(*def.name)
            .expect("internal error: undeclared proc reached definition");

        let params = def
            .params
            .iter()
            .map(|param| {
                let ty = self.lookup_type_or_default(module, &param.ty.path, diags);
                Param(*param.name, ty)
            })
            .collect();
        let ret = def
            .ret_ty
            .as_ref()
            .map(|ty| self.lookup_type_or_default(module, &ty.path, diags));
        (
            *proc_id,
            ProcDef {
                kind: ProcKind::Proc,
                name: def.name.name,
                params,
                param_ids: SmolVec::new(),
                ret,
            },
        )
    }

    fn define_route_or_auto(
        &self,
        module: &FileModule<'prog>,
        def_name: &ast::Ident,
        kind: ProcKind,
    ) -> (Id<ProcDef>, ProcDef) {
        let proc_id = module
            .namespace
            .lookup_proc(def_name.name)
            .expect("internal error: undeclared route/automation reached definition");
        (
            *proc_id,
            ProcDef {
                kind,
                name: def_name.name,
                params: SmolVec::new(),
                param_ids: SmolVec::new(),
                ret: Some(Ty::Unit),
            },
        )
    }

    fn lookup_type_or_default(
        &self,
        module: &FileModule<'prog>,
        path: &ast::PathIdent<'prog>,
        diags: &mut Diagnostics,
    ) -> Ty {
        if let Some(ty) = module
            .namespace
            .lookup_type_path(path, &self.modules, self.root_id)
        {
            ty
        } else {
            emit_span(diags, path.span, format!("unknown type `{path}`"));
            Ty::Error
        }
    }
}

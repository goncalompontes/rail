use std::{
    collections::HashMap,
    fmt,
    fs::{self, File},
    io::Read,
    iter,
    ops::Range,
    path::Path,
};

use bumpalo::Bump;
use chumsky::{Parser, span::SimpleSpan};

use lasso::Spur;
use smolvec::SmolVec;

use crate::{
    ast::{self, ImportDecl, Program, ProgramItem},
    diagnostic::Diagnostic,
    interner, lexer,
    parser::{self, ParseState},
    recode::{
        semantic::check::module_tree::{FileModule, FolderModule, ModuleId, ModuleKind},
        semantic::check::namespace::{ImportKind, Namespace},
        semantic::check::resolve::Resolve,
        semantic::check::store::DefStore,
        core::id::Id,
        core::id_vec::IdVec,
        semantic::ir::ty::{CompDef, DeviceDef, DeviceKind, Field, Param, ProcDef, ProcKind, Ty},
    },
};

pub type Diagnostics = Vec<Diagnostic>;

/// Each built-in device entry:
/// (type_name, kind, [(field_name, field_ty)], [(method_name, [(param_name, param_ty)])])
const DEVICE_TYPES: &[(&str, DeviceKind, &[(&str, Ty)], &[(&str, &[(&str, Ty)])])] = &[
    (
        "turnout",
        DeviceKind::Turnout,
        &[("pin", Ty::Int), ("addr", Ty::Int)],
        &[("throw", &[]), ("close", &[])],
    ),
    (
        "signal",
        DeviceKind::Signal,
        &[("pin", Ty::Int), ("addr", Ty::Int)],
        &[("red", &[]), ("green", &[]), ("amber", &[])],
    ),
    (
        "sensor",
        DeviceKind::Sensor,
        &[("pin", Ty::Int)],
        &[("wait", &[])],
    ),
    (
        "loco",
        DeviceKind::Loco,
        &[("addr", Ty::Int)],
        &[
            ("forward", &[("speed", Ty::Int)]),
            ("reverse", &[("speed", Ty::Int)]),
            ("stop", &[]),
            ("set_speed", &[("speed", Ty::Int)]),
            ("function_on", &[("n", Ty::Int)]),
            ("function_off", &[("n", Ty::Int)]),
        ],
    ),
    ("roster", DeviceKind::Roster, &[], &[]),
];

pub struct Env<'prog> {
    pub modules: IdVec<ModuleKind<'prog>>,
    pub root_id: ModuleId<'prog>,
    pub store: DefStore,
    pub arena: &'prog Bump,
}

impl<'prog> Env<'prog> {
    #[allow(clippy::missing_errors_doc)]
    pub fn build(source_dir: &Path, arena: &'prog Bump) -> Result<Self, Diagnostics> {
        let mut modules = IdVec::new();
        let store = DefStore::new();
        let mut diags = Diagnostics::new();
        let mut fs_errors: Vec<String> = Vec::new();

        // ── Pass 0: Walk directory and parse ─────────────
        let root_id = Self::walk_dir(
            arena,
            &mut modules,
            source_dir,
            Path::new("."),
            &mut fs_errors,
        );

        for err in &fs_errors {
            emit(&mut diags, 0..0, err);
        }

        let Some(root_id) = root_id else {
            emit(&mut diags, 0..0, "no .rail files found in source directory");
            return Err(diags);
        };

        let mut env = Env {
            modules,
            root_id,
            store,
            arena,
        };

        // ── Register built-in device types ───────────────
        env.register_builtins();

        // ── Pass 1: Declare ──────────────────────────────
        env.declare(&mut diags);

        // ── Pass 2a: Resolve imports ─────────────────────
        env.resolve_imports(&mut diags);

        // ── Pass 2b: Define ──────────────────────────────
        env.define(&mut diags);

        // ── Pass 3: Resolve name bindings ────────────────
        Resolve::resolve(&mut env.modules, &mut env.store, env.root_id, &mut diags);

        if !diags.is_empty() {
            return Err(diags);
        }

        Ok(env)
    }

    // ── Pass 1: Declare ──────────────────────────────────

    fn declare(&mut self, diags: &mut Diagnostics) {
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

    // ── Pass 2a: Resolve imports ─────────────────────────

    fn resolve_imports(&mut self, diags: &mut Diagnostics) {
        // First pass: collect (importer_id, span, resolved_target, kind)
        // Resolve each import's module path immediately.
        let mut resolved: Vec<(
            ModuleId<'prog>,
            SimpleSpan,
            Option<ModuleId<'prog>>,
            ImportKind<'prog>,
        )> = Vec::new();

        for (id, module) in self.modules.iter() {
            let ModuleKind::File(file) = module else {
                continue;
            };

            for item in file.program.items {
                match item {
                    ProgramItem::Import(ImportDecl::Wildcard { path, span }) => {
                        let segs: Vec<Spur> = path.segments.iter().map(|s| s.name).collect();
                        let target = self.resolve_path_by_segments(&segs);
                        resolved.push((id, *span, target, ImportKind::Wildcard));
                    }
                    ProgramItem::Import(ImportDecl::Selected { path, names }) => {
                        let segs: Vec<Spur> = path.segments.iter().map(|s| s.name).collect();
                        let target = self.resolve_path_by_segments(&segs);

                        // Check visibility of each imported name via namespace lookup.
                        if let Some(target_id) = target
                            && let ModuleKind::File(target_file) = &self.modules[target_id]
                        {
                            for &name in *names {
                                if let Some(ast::Visibility::Private) =
                                    target_file.namespace.lookup_proc_visibility(name)
                                {
                                    let name_str = interner::resolve(name);
                                    emit_span(
                                        diags,
                                        path.span,
                                        format!(
                                            "`{name_str}` is private \
                                                 and cannot be imported"
                                        ),
                                    );
                                }
                            }
                        }

                        resolved.push((id, path.span, target, ImportKind::Selected(names)));
                    }
                    _ => {}
                }
            }
        }

        // Second pass: apply imports (write to each module's namespace)
        for (importer_id, span, target, kind) in &resolved {
            match target {
                Some(target_id) => {
                    let ModuleKind::File(file) = self.modules.get_mut(importer_id) else {
                        continue;
                    };
                    file.namespace.insert_import(*target_id, *kind);
                }
                None => {
                    emit_span(diags, *span, "module not found in import path");
                }
            }
        }
    }

    fn resolve_path_by_segments(&self, segs: &[Spur]) -> Option<ModuleId<'prog>> {
        let mut current = self.root_id;
        for &seg in segs {
            let ModuleKind::Folder(ref folder) = self.modules[current] else {
                return None;
            };
            current = *folder.children.get(&seg)?;
        }
        Some(current)
    }

    // ── Pass 0: Directory traversal ──────────────────────

    fn walk_dir(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        dir: &Path,
        rel: &Path,
        errors: &mut Vec<String>,
    ) -> Option<ModuleId<'prog>> {
        let entries = Self::read_dir_entries(dir, errors)?;

        let mut curr: Option<FolderModule> = None;

        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(e) => {
                    errors.push(format!("failed to read entry: {e}"));
                    continue;
                }
            };
            let path = entry.path();
            let rel = rel.join(entry.file_name());

            if path.is_file() && path.extension().is_some_and(|e| e == "rail") {
                Self::process_file(arena, modules, &path, &rel, errors, &mut curr);
            } else if path.is_dir() {
                Self::process_subdir(arena, modules, &path, &rel, &entry, errors, &mut curr);
            }
        }

        curr.map(|folder| modules.insert(ModuleKind::Folder(folder)))
    }

    fn read_dir_entries(dir: &Path, errors: &mut Vec<String>) -> Option<fs::ReadDir> {
        match fs::read_dir(dir) {
            Ok(e) => Some(e),
            Err(e) => {
                errors.push(format!("failed to read directory {}: {}", dir.display(), e));
                None
            }
        }
    }

    fn process_file(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        path: &Path,
        rel: &Path,
        errors: &mut Vec<String>,
        curr: &mut Option<FolderModule<'prog>>,
    ) {
        let parent = curr.get_or_insert_default();
        Self::insert_file_module(arena, modules, parent, path, rel, errors);
    }

    fn process_subdir(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        path: &Path,
        rel: &Path,
        entry: &fs::DirEntry,
        errors: &mut Vec<String>,
        curr: &mut Option<FolderModule<'prog>>,
    ) {
        let Some(sub) = Self::walk_dir(arena, modules, path, rel, errors) else {
            return;
        };
        let parent = curr.get_or_insert_default();
        let stem = interner::intern(&entry.file_name().to_string_lossy());
        parent.children.insert(stem, sub);
    }

    // ── File creation ────────────────────────────────────

    fn insert_file_module(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        parent: &mut FolderModule<'prog>,
        path: &Path,
        rel: &Path,
        errors: &mut Vec<String>,
    ) {
        let Some(stem) = Self::file_stem(path) else {
            errors.push(format!("file {} has no stem", path.display()));
            return;
        };

        let source = match Self::read_source(path) {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("failed to read {}: {}", path.display(), e));
                return;
            }
        };

        let Some(prog) = Self::parse_source(arena, &source, errors) else {
            return;
        };

        let id = modules.insert(ModuleKind::File(FileModule {
            program: prog,
            namespace: Namespace::with_builtins(),
            rel_path: rel.to_path_buf(),
            binds: HashMap::new(),
            proc_refs: HashMap::new(),
            startup_proc: None,
        }));
        parent.children.insert(stem, id);
    }

    fn file_stem(path: &Path) -> Option<Spur> {
        path.file_stem()
            .map(|s| interner::intern(&s.to_string_lossy()))
    }

    fn read_source(path: &Path) -> Result<String, std::io::Error> {
        let mut content = String::new();
        File::open(path).and_then(|mut f| f.read_to_string(&mut content))?;
        Ok(content)
    }

    fn parse_source(
        arena: &'prog Bump,
        source: &str,
        errors: &mut Vec<String>,
    ) -> Option<&'prog Program<'prog>> {
        let stream = lexer::token_stream(source);
        let mut state = ParseState::new(arena);

        match parser::program::program_parser()
            .parse_with_state(stream, &mut state)
            .into_result()
        {
            Ok(p) => Some(p),
            Err(errs) => {
                for err in &errs {
                    errors.push(err.to_string());
                }
                None
            }
        }
    }
}

impl<'prog> Env<'prog> {
    /// Register built-in device types (Turnout, Signal, Sensor, Loco, Roster)
    /// into every module's namespace before user declarations are processed.
    ///
    /// For each device type:
    /// - Allocates a `DeviceDef` in `DefStore`
    /// - Creates `ProcDef` entries for all device methods and stores them in `DeviceDef.methods`
    /// - Registers the type name (e.g. `turnout`) in each module's `types` namespace
    ///
    /// No constructor procs or method procs are registered in the `procs` namespace —
    /// methods are resolved via `DeviceDef.methods` lookup at type-check time.
    ///
    /// This must be called before `declare()` so that user code can reference
    /// device type names in type annotations.
    pub fn register_builtins(&mut self) {
        let implicit_id = self.store.allocate_device();
        let implicit_methods: [(&str, &[(&str, Ty)]); 6] = [
            ("forward", &[("speed", Ty::Int)]),
            ("reverse", &[("speed", Ty::Int)]),
            ("stop", &[]),
            ("set_speed", &[("speed", Ty::Int)]),
            ("function_on", &[("n", Ty::Int)]),
            ("function_off", &[("n", Ty::Int)]),
        ];
        let method_defs: SmolVec<(Spur, Id<ProcDef>)> = implicit_methods
            .iter()
            .map(|(method_name, params)| {
                let proc = ProcDef {
                    kind: ProcKind::Proc,
                    name: interner::intern(method_name),
                    params: iter::once(Param(interner::intern("self"), Ty::Device(implicit_id)))
                        .chain(params.iter().map(|(param_name, param_ty)| {
                            Param(interner::intern(param_name), *param_ty)
                        }))
                        .collect(),
                    param_ids: SmolVec::new(),
                    ret: Some(Ty::Unit),
                };
                (interner::intern(method_name), self.store.insert_proc(proc))
            })
            .collect();
        let implicit_def = DeviceDef {
            kind: DeviceKind::ImplicitLoco,
            fields: SmolVec::new(),
            methods: method_defs,
            pin_requirements: Vec::new(),
        };
        self.store.define_device(&implicit_id, implicit_def);

        for (_, module) in self.modules.iter_mut() {
            let ModuleKind::File(module) = module else {
                continue;
            };

            for (type_name, kind, fields, methods) in DEVICE_TYPES {
                let name = interner::intern(type_name);

                // Skip if already declared (user code shadowing not allowed)
                if module.namespace.lookup_type(name).is_some() {
                    continue;
                }

                let id = self.store.allocate_device();

                let method_defs: SmolVec<(Spur, Id<ProcDef>)> = methods
                    .iter()
                    .map(|(method_name, params)| {
                        let proc = ProcDef {
                            kind: ProcKind::Proc,
                            name: interner::intern(method_name),
                            params: iter::once(Param(interner::intern("self"), Ty::Device(id)))
                                .chain(params.iter().map(|(param_name, param_ty)| {
                                    Param(interner::intern(param_name), *param_ty)
                                }))
                                        .collect(),
                                    param_ids: SmolVec::new(),
                                    ret: Some(Ty::Unit),
                                };
                                (interner::intern(method_name), self.store.insert_proc(proc))
                    })
                    .collect();

                let def = DeviceDef {
                    kind: *kind,
                    fields: fields
                        .iter()
                        .map(|(field_name, field_ty)| Field(interner::intern(field_name), *field_ty))
                        .collect(),
                    methods: method_defs,
                    pin_requirements: Vec::new(),
                };
                self.store.define_device(&id, def);

                module.namespace.insert_type(name, Ty::Device(id));
            }
        }
    }
}

// ── Diagnostic helpers ───────────────────────────────────

pub fn emit(diags: &mut Diagnostics, span: Range<usize>, message: impl Into<String>) {
    diags.push(Diagnostic {
        span,
        message: message.into(),
        notes: vec![],
    });
}

pub fn emit_span(diags: &mut Diagnostics, span: SimpleSpan, message: impl Into<String>) {
    emit(diags, span.start..span.end, message);
}

impl fmt::Display for ast::PathIdent<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, seg) in self.segments.iter().enumerate() {
            if i > 0 {
                f.write_str("::")?;
            }
            write!(f, "{}", interner::resolve(seg.name))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recode::semantic::check::module_tree::{FileModule, ModuleKind};
    use crate::recode::semantic::check::store::DefStore;
    use crate::recode::core::id_vec::IdVec;
    use crate::recode::semantic::ir::ty::DeviceKind;

    #[test]
    fn device_type_table_has_five_entries() {
        assert_eq!(DEVICE_TYPES.len(), 5);
        assert_eq!(DEVICE_TYPES[0].0, "turnout");
        assert_eq!(DEVICE_TYPES[1].0, "signal");
        assert_eq!(DEVICE_TYPES[2].0, "sensor");
        assert_eq!(DEVICE_TYPES[3].0, "loco");
        assert_eq!(DEVICE_TYPES[4].0, "roster");
    }

    #[test]
    fn turnout_has_two_methods() {
        let entry = &DEVICE_TYPES[0];
        assert_eq!(entry.1, DeviceKind::Turnout);
        assert_eq!(entry.3.len(), 2);
        assert_eq!(entry.3[0].0, "throw");
        assert_eq!(entry.3[1].0, "close");
    }

    #[test]
    fn signal_has_three_methods() {
        let entry = &DEVICE_TYPES[1];
        assert_eq!(entry.1, DeviceKind::Signal);
        assert_eq!(entry.3.len(), 3);
        assert_eq!(entry.3[0].0, "red");
        assert_eq!(entry.3[1].0, "green");
        assert_eq!(entry.3[2].0, "amber");
    }

    #[test]
    fn sensor_has_one_method() {
        let entry = &DEVICE_TYPES[2];
        assert_eq!(entry.1, DeviceKind::Sensor);
        assert_eq!(entry.3.len(), 1);
        assert_eq!(entry.3[0].0, "wait");
    }

    #[test]
    fn loco_has_six_methods() {
        let entry = &DEVICE_TYPES[3];
        assert_eq!(entry.1, DeviceKind::Loco);
        assert_eq!(entry.3.len(), 6);
        assert_eq!(entry.3[0].0, "forward");
        assert_eq!(entry.3[1].0, "reverse");
        assert_eq!(entry.3[2].0, "stop");
        assert_eq!(entry.3[3].0, "set_speed");
        assert_eq!(entry.3[4].0, "function_on");
        assert_eq!(entry.3[5].0, "function_off");
    }

    #[test]
    fn roster_has_no_methods() {
        let entry = &DEVICE_TYPES[4];
        assert_eq!(entry.1, DeviceKind::Roster);
        assert!(entry.3.is_empty());
    }

    #[test]
    fn register_builtins_does_not_crash_with_empty_env() {
        use bumpalo::Bump;
        let arena = Bump::new();
        let mut env = Env {
            modules: IdVec::new(),
            root_id: IdVec::<ModuleKind>::new().allocate(),
            store: DefStore::new(),
            arena: &arena,
        };
        env.register_builtins();
    }

    #[test]
    fn register_builtins_registers_type_names_in_namespace() {
        use crate::ast::Program;
        use crate::recode::semantic::check::module_tree::FileModule;
        use crate::recode::semantic::check::namespace::Namespace;
        use bumpalo::Bump;
        use std::collections::HashMap;
        use std::path::PathBuf;

        let arena = Bump::new();

        // Build a minimal empty program
        let items: &[crate::ast::ProgramItem] = &[];
        let program = arena.alloc(Program { items });

        let mut modules = IdVec::new();
        let file_id = modules.insert(ModuleKind::File(FileModule {
            program,
            namespace: Namespace::with_builtins(),
            rel_path: PathBuf::from("test.rail"),
            binds: HashMap::new(),
            proc_refs: HashMap::new(),
            startup_proc: None,
        }));

        let store = DefStore::new();

        let mut env = Env {
            modules,
            root_id: file_id,
            store,
            arena: &arena,
        };

        env.register_builtins();

        // Verify every device type is registered in the namespace
        let first_module: &FileModule = match &env.modules[file_id] {
            ModuleKind::File(m) => m,
            _ => unreachable!(),
        };
        for (type_name, _kind, _fields, _methods) in DEVICE_TYPES {
            let spur = interner::intern(type_name);
            assert!(
                first_module.namespace.lookup_type(spur).is_some(),
                "device type `{type_name}` should be registered in namespace"
            );
        }

        // Verify methods are NOT in proc namespace
        let no_proc_names = ["throw", "close", "red", "green", "amber", "forward", "wait"];
        for name in &no_proc_names {
            let spur = interner::intern(name);
            assert!(
                first_module.namespace.lookup_proc(spur).is_none(),
                "method `{name}` should NOT be in proc namespace"
            );
        }
    }
}

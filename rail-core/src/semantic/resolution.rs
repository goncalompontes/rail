//! name resolution: mapping every identifier to its definition.
//!
//! the architecture follows rustc's approach:
//!
//! 1. **two-phase resolution** — phase 1 loads all imported modules and
//!    collects their exports. phase 2 walks the AST top-down, maintaining
//!    per-namespace scope stacks (`Rib`s), and resolves every name use.
//!
//! 2. **per-namespace ribs** — separate scope stacks for types, values,
//!    and state names. a name in the type namespace (`Signal`, `Sensor`)
//!    does not clash with the same name in the value namespace (`let signal`).
//!    this is the same design as rustc's `Namespace` enum.
//!
//! 3. **rib = a single scope** — every scope boundary (block, proc, composite,
//!    actor) pushes a new `Rib` onto the relevant namespace stacks. name lookup
//!    walks the rib stack from innermost to outermost, stopping at the first hit.
//!    shadowing is automatic: an inner rib shadows outer names.
//!
//! output is a `HashMap<NodeId, ResolvedDef>` mapping every name-use `NodeId`
//! to the definition it resolved to. the type checker later reads this map to
//! know what kind of thing each name refers to.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

use bumpalo::Bump;
use chumsky::{Parser, span::SimpleSpan};
use lasso::Spur;

use slotmap::SlotMap;

use crate::{
    ast::{
        ActorDef, BindingDecl, BindingKind, Block, CompositeDef, CompositeItem, Expr, ExprKind,
        FieldValue, Ident, ImportDecl, InitKind, PathIdent, ProcDef, Program, ProgramItem, Stmt,
        Type,
    },
    interner, lexer,
    parser::{self, NodeId, ParseState},
    semantic::ir::{BindingId, DefId, DefKind, ProcId},
};

// ── data types ─────────────────────────────────────────────

/// what a name resolved to.
///
/// each variant stores the `NodeId` of the *defining* node (the place
/// where the name was introduced), so the type checker can look up
/// the full definition tree from a single id.
///
/// `Builtin` represents Int / Bool etc. — types known to the compiler
/// that don't have a user-visible definition in any module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedDef {
    Proc(NodeId),
    Composite(NodeId),
    Binding(NodeId),
    Param(NodeId),
    CompositeField(NodeId),
    State(NodeId),
    Builtin,
}

/// cached data about a single loaded module (.rail file).
#[derive(Debug)]
pub struct ModuleData<'bump> {
    /// the fully parsed AST of the module.
    pub program: &'bump Program<'bump>,
    /// set of `pub` names that other modules can import.
    pub exports: HashSet<Spur>,
    /// same as `exports` but also carries the `ResolvedDef` for each name,
    /// so importing modules can copy the def directly into their ribs
    /// without needing to re-resolve.
    pub export_defs: HashMap<Spur, ResolvedDef>,
}

/// a single resolution error — no spans attached yet, just the kind.
/// session.rs converts these to ariadne reports (or strings) later.
#[derive(Debug)]
pub struct ResolutionError {
    pub kind: ResolutionErrorKind,
}

#[derive(Debug)]
pub enum ResolutionErrorKind {
    /// a name could not be found in any scope.
    UnresolvedName(Spur),
    /// import creates a cycle: A imports B which (transitively) imports A.
    CircularImport(PathBuf),
    /// import path does not exist on disk.
    ModuleNotFound(PathBuf),
    /// the imported file could not be parsed.
    ParseError(String),
    /// import selected a name that is not `pub` in the source module.
    PrivateImport(Spur),
}

impl fmt::Display for ResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ResolutionErrorKind::UnresolvedName(name) => {
                write!(f, "unresolved name `{}`", crate::interner::resolve(*name))
            }
            ResolutionErrorKind::CircularImport(path) => {
                write!(f, "circular import: `{}`", path.display())
            }
            ResolutionErrorKind::ModuleNotFound(path) => {
                write!(f, "module not found: `{}`", path.display())
            }
            ResolutionErrorKind::ParseError(msg) => {
                write!(f, "parse error: {msg}")
            }
            ResolutionErrorKind::PrivateImport(name) => {
                write!(f, "private import `{}`", crate::interner::resolve(*name))
            }
        }
    }
}

impl std::error::Error for ResolutionError {}

// ── rib (per-namespace scope) ──────────────────────────────

/// a single level in the scope stack, modelled after rustc's `Rib`.
///
/// each entry maps an interned name to the `ResolvedDef` it refers to.
/// `Rib` is private; only `Resolver` pushes and pops it.
#[derive(Clone)]
struct Rib {
    bindings: HashMap<Spur, ResolvedDef>,
}

impl Rib {
    fn new() -> Self {
        Rib {
            bindings: HashMap::new(),
        }
    }

    fn insert(&mut self, name: Spur, def: ResolvedDef) {
        self.bindings.insert(name, def);
    }

    fn lookup(&self, name: Spur) -> Option<&ResolvedDef> {
        self.bindings.get(&name)
    }
}

// ── resolver ──────────────────────────────────────────────

/// the main name resolution pass.
///
/// call `Resolver::new()` then `resolve()` with a parsed program.
/// the resolver is one-shot: call `resolve()` once and consume the results.
///
/// fields:
/// * `type_ribs` / `value_ribs` / `state_ribs` — per-namespace scope stacks.
/// * `modules` — cache of imported modules (keyed by relative path).
/// * `resolutions` — output map from `NodeId` of a use-site to its definition.
/// * `errors` — resolution errors collected during the walk.
pub struct Resolver<'bump> {
    type_ribs: Vec<Rib>,
    value_ribs: Vec<Rib>,
    state_ribs: Vec<Rib>,
    modules: HashMap<PathBuf, ModuleData<'bump>>,
    resolutions: HashMap<NodeId, ResolvedDef>,
    errors: Vec<ResolutionError>,

    /// `SlotMap` for generating unique `ProcIds`.
    proc_ids: SlotMap<ProcId, ()>,
    /// `SlotMap` for generating unique `BindingIds`.
    binding_ids: SlotMap<BindingId, ()>,
    /// `SlotMap` for generating unique `DefIds` (composites/fields).
    def_ids: SlotMap<DefId, ()>,
    /// Maps `NodeId` (definitions and use-sites) to their typed `DefKind`.
    typed_defs: HashMap<NodeId, DefKind>,
}

impl Default for Resolver<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'bump> Resolver<'bump> {
    #[must_use]
    pub fn new() -> Self {
        Resolver {
            type_ribs: Vec::new(),
            value_ribs: Vec::new(),
            state_ribs: Vec::new(),
            modules: HashMap::new(),
            resolutions: HashMap::new(),
            errors: Vec::new(),
            proc_ids: SlotMap::with_key(),
            binding_ids: SlotMap::with_key(),
            def_ids: SlotMap::with_key(),
            typed_defs: HashMap::new(),
        }
    }

    /// run both phases of name resolution and return the results.
    ///
    /// phase 1 loads all imported modules recursively (populates `self.modules`).
    /// phase 2 walks the entire AST and resolves every name (populates
    /// `self.resolutions` and `self.errors`).
    #[allow(clippy::type_complexity)]
    pub fn resolve(
        &mut self,
        program: &'bump Program<'bump>,
        source_dir: &Path,
        arena: &'bump Bump,
    ) -> (
        HashMap<NodeId, ResolvedDef>,
        HashMap<PathBuf, ModuleData<'bump>>,
        Vec<ResolutionError>,
        HashMap<NodeId, DefKind>,
    ) {
        // phase 1: load all modules recursively
        self.load_modules(program, source_dir, arena);

        // phase 2: walk the ast, resolve names
        self.resolve_program(program);

        // take() lets us move out while &mut self is still alive
        (
            std::mem::take(&mut self.resolutions),
            std::mem::take(&mut self.modules),
            std::mem::take(&mut self.errors),
            std::mem::take(&mut self.typed_defs),
        )
    }

    /// Allocate a new unique [`ProcId`].
    fn alloc_proc_id(&mut self) -> ProcId {
        self.proc_ids.insert(())
    }

    /// Allocate a new unique [`BindingId`].
    fn alloc_binding_id(&mut self) -> BindingId {
        self.binding_ids.insert(())
    }

    /// Allocate a new unique [`DefId`].
    fn alloc_def_id(&mut self) -> DefId {
        self.def_ids.insert(())
    }

    // ── phase 1: module loading ───────────────────────────────

    /// kick off recursive module loading from the root program.
    fn load_modules(
        &mut self,
        program: &'bump Program<'bump>,
        source_dir: &Path,
        arena: &'bump Bump,
    ) {
        let mut loading = HashSet::new();
        self.load_module_recursive(program, source_dir, arena, &mut loading);
    }

    /// recursively follow `import` declarations, parse the target files,
    /// and collect their exports.
    ///
    /// `loading` tracks modules currently on the call stack — if we
    /// encounter one again, that's a circular import.
    fn load_module_recursive(
        &mut self,
        program: &'bump Program<'bump>,
        source_dir: &Path,
        arena: &'bump Bump,
        loading: &mut HashSet<PathBuf>,
    ) {
        for item in program.items {
            let import = match item {
                ProgramItem::Import(import) => *import,
                _ => continue,
            };

            let rel_path = import.to_file_path().with_extension("rail");
            let full_path = source_dir.join(&rel_path);

            // circuit breaker: already being loaded → circular import
            if loading.contains(&rel_path) {
                self.errors.push(ResolutionError {
                    kind: ResolutionErrorKind::CircularImport(rel_path),
                });
                continue;
            }

            // already loaded — skip
            if self.modules.contains_key(&rel_path) {
                continue;
            }

            loading.insert(rel_path.clone());

            let imported_program = match parse_file(&full_path, arena) {
                Ok(p) => p,
                Err(e) => {
                    self.errors.push(e);
                    // important: remove from loading even on error, so
                    // sibling imports in the same module don't get false
                    // circular-import errors.
                    loading.remove(&rel_path);
                    continue;
                }
            };

            // recurse into the imported module's own imports
            self.load_module_recursive(imported_program, source_dir, arena, loading);

            let export_defs = Self::collect_export_defs(imported_program);
            let exports = export_defs.keys().copied().collect();
            self.modules.insert(
                rel_path.clone(),
                ModuleData {
                    program: imported_program,
                    exports,
                    export_defs,
                },
            );

            // done with this import — remove from the loading set
            loading.remove(&rel_path);
        }
    }

    /// walk a module's top-level items and collect `pub` names.
    ///
    /// composites are always exported (they are types, always public).
    /// only `pub proc` and *all* `let` bindings are exported.
    fn collect_export_defs(program: &'bump Program<'bump>) -> HashMap<Spur, ResolvedDef> {
        let mut defs = HashMap::new();
        for item in program.items {
            match item {
                ProgramItem::Proc(p) if p.public => {
                    defs.insert(p.name.name, ResolvedDef::Proc(p.id));
                }
                ProgramItem::Composite(c) => {
                    defs.insert(c.name.name, ResolvedDef::Composite(c.id));
                }
                ProgramItem::Binding(b) => {
                    defs.insert(b.name.name, ResolvedDef::Binding(b.id));
                }
                _ => {}
            }
        }
        defs
    }

    // ── phase 2: name resolution ─────────────────────────────

    /// top-level entry for phase 2:
    ///   1. push module ribs (names into scopes)
    ///   2. pre-allocate typed IDs for all top-level definitions
    ///      (so forward references within the same module work)
    ///   3. walk every item and resolve names
    fn resolve_program(&mut self, program: &'bump Program<'bump>) {
        self.push_module_ribs(program);

        // Pre-allocate typed IDs for all top-level definitions so that
        // forward references (e.g. proc A calls proc B defined later)
        // can find the correct DefKind.
        for item in program.items {
            self.alloc_typed_defs(item);
        }

        for item in program.items {
            self.resolve_item(item);
        }
    }

    /// Pre-allocate a typed [`DefKind`] for every top-level definition.
    ///
    /// This runs *before* any name-resolution walking so that use-sites
    /// can look up the definition's `DefKind` without ordering constraints.
    fn alloc_typed_defs(&mut self, item: &'bump ProgramItem<'bump>) {
        match item {
            ProgramItem::Proc(p) => {
                if let Some(intrinsic_name) = p.intrinsic_name() {
                    // Intrinsic procs are not regular procedures — they get
                    // a DefKind::Intrinsic so later passes can special-case them.
                    self.typed_defs.insert(p.id, DefKind::Intrinsic(intrinsic_name));
                } else {
                    let proc_id = self.alloc_proc_id();
                    self.typed_defs.insert(p.id, DefKind::Proc(proc_id));
                }
            }
            ProgramItem::Binding(b) => {
                let binding_id = self.alloc_binding_id();
                self.typed_defs.insert(b.id, DefKind::Binding(binding_id));
            }
            ProgramItem::Composite(c) => {
                let def_id = self.alloc_def_id();
                self.typed_defs.insert(c.id, DefKind::Composite(def_id));
                for field in c.fields {
                    let field_id = self.alloc_def_id();
                    self.typed_defs.insert(field.name.id, DefKind::Field(field_id));
                }
            }
            _ => {}
        }
    }

    /// build initial module-level ribs.
    ///
    /// the module rib contains:
    /// * built-in types (Int, Bool) — always available.
    /// * every top-level item's name (proc → type rib, binding → value rib).
    ///
    /// imports are NOT processed here — they are handled by `resolve_import`,
    /// which mutates the rib after it's been pushed onto the stack.
    fn push_module_ribs(&mut self, program: &'bump Program<'bump>) {
        let mut type_rib = Rib::new();
        let mut value_rib = Rib::new();

        // built-in types — these don't have a NodeId, so we use Builtin.
        type_rib.insert(interner::intern("Int"), ResolvedDef::Builtin);
        type_rib.insert(interner::intern("Bool"), ResolvedDef::Builtin);
        type_rib.insert(interner::intern("Float"), ResolvedDef::Builtin);
        type_rib.insert(interner::intern("String"), ResolvedDef::Builtin);

        for item in program.items {
            match item {
                ProgramItem::Proc(p) => {
                    type_rib.insert(p.name.name, ResolvedDef::Proc(p.id));
                }
                ProgramItem::Composite(c) => {
                    type_rib.insert(c.name.name, ResolvedDef::Composite(c.id));
                }
                ProgramItem::Binding(b) => {
                    value_rib.insert(b.name.name, ResolvedDef::Binding(b.id));
                }
                _ => {}
            }
        }

        self.type_ribs.push(type_rib);
        self.value_ribs.push(value_rib);
    }

    /// dispatch to the right handler based on item kind.
    fn resolve_item(&mut self, item: &'bump ProgramItem<'bump>) {
        match item {
            ProgramItem::Import(import) => self.resolve_import(import),
            ProgramItem::Proc(p) => self.resolve_proc(p),
            ProgramItem::Composite(c) => self.resolve_composite(c),
            ProgramItem::Binding(b) => self.resolve_binding(b),
            ProgramItem::Startup(block) => self.resolve_block(block),
        }
    }

    /// Inserts a resolved definition into the appropriate rib (type or value
    /// namespace). Procs and composites go into the type rib; bindings go into
    /// the value rib; everything else is ignored (params, fields, state, builtins).
    fn insert_import_into_ribs(
        type_rib: &mut Rib,
        value_rib: &mut Rib,
        name: Spur,
        def: ResolvedDef,
    ) {
        match def {
            ResolvedDef::Proc(_) | ResolvedDef::Composite(_) => {
                type_rib.insert(name, def);
            }
            ResolvedDef::Binding(_) => {
                value_rib.insert(name, def);
            }
            _ => {}
        }
    }

    /// merge imported names into the current module's ribs.
    ///
    /// the import *must* already have been loaded during phase 1 — if it
    /// wasn't (e.g. the path doesn't exist), we just emit an error.
    /// otherwise we copy the export defs into the correct namespace rib.
    fn resolve_import(&mut self, import: &'bump ImportDecl<'bump>) {
        let rel_path = import.to_file_path().with_extension("rail");
        let Some(module_data) = self.modules.get(&rel_path) else {
            self.errors.push(ResolutionError {
                kind: ResolutionErrorKind::ModuleNotFound(rel_path),
            });
            return;
        };

        let type_rib = self.type_ribs.last_mut().expect("no type rib");
        let value_rib = self.value_ribs.last_mut().expect("no value rib");

        match import {
            ImportDecl::Wildcard { .. } => {
                for (&name, &def) in &module_data.export_defs {
                    Self::insert_import_into_ribs(type_rib, value_rib, name, def);
                }
            }
            ImportDecl::Selected { names, .. } => {
                for &name in *names {
                    if let Some(&def) = module_data.export_defs.get(&name) {
                        Self::insert_import_into_ribs(type_rib, value_rib, name, def);
                    } else {
                        self.errors.push(ResolutionError {
                            kind: ResolutionErrorKind::PrivateImport(name),
                        });
                    }
                }
            }
        }
    }

    /// resolve a proc: push param ribs, resolve types and body, then pop.
    ///
    /// param names go into the value namespace so that the body can
    /// reference them. param types are resolved immediately (they may
    /// reference other types). the return type is also resolved.
    fn resolve_proc(&mut self, proc: &'bump ProcDef<'bump>) {
        // Allocate a typed ProcId (no-op if already allocated by pre-pass).
        if !self.typed_defs.contains_key(&proc.id) {
            let pid = self.alloc_proc_id();
            self.typed_defs.insert(proc.id, DefKind::Proc(pid));
        }

        let mut param_rib = Rib::new();
        for param in proc.params {
            param_rib.insert(param.name.name, ResolvedDef::Param(param.name.id));
            self.resolve_type(&param.ty);
        }
        self.value_ribs.push(param_rib);

        if let Some(ret_ty) = &proc.ret_ty {
            self.resolve_type(ret_ty);
        }

        self.resolve_block(proc.body);
        self.value_ribs.pop();
    }

    /// resolve a composite: push field ribs, resolve body items, pop.
    ///
    /// composite fields act as named parameters — they go into the value
    /// namespace so that the inline actor and proc definitions can
    /// reference them by name.
    fn resolve_composite(&mut self, comp: &'bump CompositeDef<'bump>) {
        let mut field_rib = Rib::new();
        for field in comp.fields {
            field_rib.insert(field.name.name, ResolvedDef::CompositeField(field.name.id));
        }
        self.value_ribs.push(field_rib);

        for item in comp.items {
            match item {
                CompositeItem::Proc(p) => self.resolve_proc(p),
                CompositeItem::Actor(a) => self.resolve_actor(a),
            }
        }

        self.value_ribs.pop();
    }

    /// resolve an actor: push state names into a separate namespace.
    ///
    /// state names live in their own namespace (separate from types and
    /// values) because transition targets are state references, not value
    /// references. the condition and action expressions are resolved in
    /// the value namespace as usual.
    fn resolve_actor(&mut self, actor: &'bump ActorDef<'bump>) {
        let mut state_rib = Rib::new();
        for state in actor.states {
            state_rib.insert(state.name.name, ResolvedDef::State(state.id));
        }
        self.state_ribs.push(state_rib);

        for state in actor.states {
            for trans in state.transitions {
                if let Some(cond) = &trans.condition {
                    self.resolve_expr(cond);
                }
                self.resolve_state_ref(&trans.target);
                if let Some(action) = &trans.action {
                    self.resolve_expr(action);
                }
            }
        }

        self.state_ribs.pop();
    }

    /// resolve a block: push a fresh value rib, walk statements, pop.
    ///
    /// each block introduces a new scope — `let` bindings inside the block
    /// shadow outer names.
    fn resolve_block(&mut self, block: &'bump Block<'bump>) {
        self.value_ribs.push(Rib::new());

        for stmt in block.stmts {
            self.resolve_stmt(stmt);
        }

        self.value_ribs.pop();
    }

    /// resolve a single statement.
    ///
    /// for `let` bindings: first resolve the initializer expression, then
    /// insert the new name into the current value rib (so subsequent
    /// statements in the same block see it).
    fn resolve_stmt(&mut self, stmt: &'bump Stmt<'bump>) {
        match stmt {
            Stmt::Expr(e) => self.resolve_expr(e),
            Stmt::Block(b) => self.resolve_block(b),
            Stmt::Binding { name, value, .. } => {
                self.resolve_expr(value);
                // Allocate a typed BindingId for block-level let bindings.
                let bid = self.alloc_binding_id();
                self.typed_defs.insert(name.id, DefKind::Binding(bid));
                if let Some(rib) = self.value_ribs.last_mut() {
                    rib.insert(name.name, ResolvedDef::Binding(name.id));
                }
            }
        }
    }

    /// resolve a top-level binding declaration.
    ///
    /// this is different from a block-level `let` — the binding's *name*
    /// is already in the module-level value rib (pushed by
    /// `push_module_ribs`). here we just resolve the right-hand side.
    fn resolve_binding(&mut self, binding: &'bump BindingDecl<'bump>) {
        // Allocate a typed BindingId (no-op if already allocated by pre-pass).
        if !self.typed_defs.contains_key(&binding.id) {
            let bid = self.alloc_binding_id();
            self.typed_defs.insert(binding.id, DefKind::Binding(bid));
        }

        match &binding.value {
            BindingKind::Const(e) => self.resolve_expr(e),
            BindingKind::Init(init) => {
                self.resolve_type(&init.ty);
                match &init.kind {
                    InitKind::Positional(args) => {
                        for arg in *args {
                            self.resolve_expr(arg);
                        }
                    }
                    InitKind::Named(fields) => {
                        for field in *fields {
                            if let FieldValue::Ref(ident) = &field.value {
                                self.resolve_value_ref(ident);
                            }
                            if let FieldValue::Inline(init) = &field.value {
                                self.resolve_type(&init.ty);
                            }
                        }
                    }
                }
            }
        }
    }

    /// walk an expression, resolving all name references within.
    ///
    /// postfix operations (`.field`, `.method()`, `(...)`) are *not*
    /// resolved here — they are deferred to type checking, which has the
    /// receiver's type and can do proper method lookup. we still walk
    /// into the receiver and arguments because they may contain prefix
    /// names that need resolution.
    fn resolve_expr(&mut self, expr: &'bump Expr<'bump, SimpleSpan>) {
        match expr.kind {
            ExprKind::Lit(_) => {}
            ExprKind::Path(path) => self.resolve_path(path),
            ExprKind::Block(b) => self.resolve_block(b),
            ExprKind::Field { receiver, .. } => self.resolve_expr(receiver),
            ExprKind::Call { callee, args } | ExprKind::MethodCall { callee, args, .. } => {
                self.resolve_expr(callee);
                for arg in *args {
                    self.resolve_expr(arg);
                }
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.resolve_expr(lhs);
                self.resolve_expr(rhs);
            }
            ExprKind::Unary { expr, .. } => self.resolve_expr(expr),
            ExprKind::If { cond, then, else_ } => {
                self.resolve_expr(cond);
                self.resolve_expr(then);
                if let Some(else_) = else_ {
                    self.resolve_expr(else_);
                }
            }
            ExprKind::Paren(inner) => self.resolve_expr(inner),
        }
    }

    /// Given a [`ResolvedDef`], look up the definition's [`DefKind`] from
    /// the pre-allocated `typed_defs` map.
    fn resolved_def_to_kind(&self, def: ResolvedDef) -> Option<DefKind> {
        match def {
            ResolvedDef::Builtin => Some(DefKind::Builtin),
            ResolvedDef::Proc(id)
            | ResolvedDef::Composite(id)
            | ResolvedDef::Binding(id)
            | ResolvedDef::Param(id)
            | ResolvedDef::CompositeField(id)
            | ResolvedDef::State(id) => self.typed_defs.get(&id).copied(),
        }
    }

    /// Record both `resolutions` and `typed_defs` for a use-site node.
    fn record_resolution(&mut self, use_id: NodeId, def: ResolvedDef) {
        self.resolutions.insert(use_id, def);
        if let Some(kind) = self.resolved_def_to_kind(def) {
            self.typed_defs.insert(use_id, kind);
        }
    }

    /// resolve a `PathIdent` used in expression position.
    ///
    /// we check the value namespace first, then fall back to the type
    /// namespace. this allows using type names in expression context
    /// (e.g. passing a proc as a value), which matches rustc's behaviour
    /// where a `Path` can resolve to either a value or a type.
    fn resolve_path(&mut self, path: &'bump PathIdent<'bump, SimpleSpan>) {
        let name = path.segments[0].name;
        let id = path.segments[0].id;

        if let Some(def) = self.lookup_value(name).or_else(|| self.lookup_type(name)) {
            self.record_resolution(id, def);
        } else {
            self.errors.push(ResolutionError {
                kind: ResolutionErrorKind::UnresolvedName(name),
            });
        }
    }

    /// resolve a `Type` node — looks up the first segment in the type namespace.
    fn resolve_type(&mut self, ty: &'bump Type<'bump, SimpleSpan>) {
        let name = ty.path.segments[0].name;
        let id = ty.path.segments[0].id;

        if let Some(def) = self.lookup_type(name) {
            self.record_resolution(id, def);
        } else {
            self.errors.push(ResolutionError {
                kind: ResolutionErrorKind::UnresolvedName(name),
            });
        }
    }

    /// resolve a value reference (a bare `Ident`, e.g. in `FieldValue::Ref`).
    fn resolve_value_ref(&mut self, ident: &Ident<SimpleSpan>) {
        if let Some(def) = self.lookup_value(ident.name) {
            self.record_resolution(ident.id, def);
        } else {
            self.errors.push(ResolutionError {
                kind: ResolutionErrorKind::UnresolvedName(ident.name),
            });
        }
    }

    /// resolve a state reference in a transition target.
    fn resolve_state_ref(&mut self, ident: &Ident<SimpleSpan>) {
        if let Some(def) = self.lookup_state(ident.name) {
            self.record_resolution(ident.id, def);
        } else {
            self.errors.push(ResolutionError {
                kind: ResolutionErrorKind::UnresolvedName(ident.name),
            });
        }
    }

    // -- namespace lookup helpers ----------------------------------

    /// walk the value rib stack from innermost to outermost.
    fn lookup_value(&self, name: Spur) -> Option<ResolvedDef> {
        for rib in self.value_ribs.iter().rev() {
            if let Some(def) = rib.lookup(name) {
                return Some(*def);
            }
        }
        None
    }

    /// walk the type rib stack from innermost to outermost.
    fn lookup_type(&self, name: Spur) -> Option<ResolvedDef> {
        for rib in self.type_ribs.iter().rev() {
            if let Some(def) = rib.lookup(name) {
                return Some(*def);
            }
        }
        None
    }

    /// walk the state rib stack from innermost to outermost.
    fn lookup_state(&self, name: Spur) -> Option<ResolvedDef> {
        for rib in self.state_ribs.iter().rev() {
            if let Some(def) = rib.lookup(name) {
                return Some(*def);
            }
        }
        None
    }
}

// ── file parsing helper ────────────────────────────────────

/// parse a single `.rail` file from disk.
///
/// `pub(crate)` so that `session.rs` can reuse this for the main file,
/// avoiding a duplicate of the same parsing logic.
pub(crate) fn parse_file<'ast>(
    path: &Path,
    arena: &'ast Bump,
) -> Result<&'ast Program<'ast>, ResolutionError> {
    let mut buffer = String::new();
    match File::open(path).and_then(|mut file| file.read_to_string(&mut buffer)) {
        Ok(_) => {}
        Err(_) => {
            return Err(ResolutionError {
                kind: ResolutionErrorKind::ModuleNotFound(path.into()),
            });
        }
    }

    let stream = lexer::token_stream(&buffer);
    let mut state = ParseState::new(arena);
    let res = parser::program::program_parser()
        .parse_with_state(stream, &mut state)
        .into_result();
    res.map_err(|diags| {
        let msg = diags
            .into_iter()
            .next()
            .map_or_else(|| "unknown parse error".into(), |d| d.to_string());
        ResolutionError {
            kind: ResolutionErrorKind::ParseError(msg),
        }
    })
}

// ── tests ──────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use std::path::Path;

    use crate::{
        lexer::lex,
        parser::{self, NodeId, ParseState},
    };

    use super::*;

    /// helper: parse a source string and run the resolver on it.
    fn resolve_source(source: &str) -> (HashMap<NodeId, ResolvedDef>, Vec<ResolutionError>, HashMap<NodeId, DefKind>) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);
        let program = parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
            .unwrap();

        let mut resolver = Resolver::new();
        let (resolutions, _modules, errors, typed_defs) = resolver.resolve(program, Path::new("."), &arena);
        (resolutions, errors, typed_defs)
    }

    #[test]
    fn resolve_let_binding() {
        // a binding should be able to reference another binding
        let (resolutions, errors, _typed_defs) = resolve_source("let x = const 42 let y = const x");
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
        assert!(
            !resolutions.is_empty(),
            "expected at least one binding resolution, got {}",
            resolutions.len()
        );
    }

    #[test]
    fn resolve_proc_call() {
        // `foo` in `bar`'s body should resolve to the proc definition
        let (resolutions, errors, _typed_defs) = resolve_source("proc foo() { } proc bar() { foo(); }");
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");

        let n = resolutions.len();
        assert!(n >= 1, "expected at least one resolution, got {n}");
    }

    #[test]
    fn resolve_unresolved_name() {
        // `bar` is not defined anywhere → error
        let (_, errors, _typed_defs) = resolve_source("proc foo() { bar(); }");
        assert_eq!(errors.len(), 1, "should report exactly one unresolved name");
        assert!(matches!(
            errors[0].kind,
            ResolutionErrorKind::UnresolvedName(_)
        ));
    }

    #[test]
    fn resolve_unresolved_let() {
        // `z` in `let x = const z` is not defined → error
        let (_, errors, _typed_defs) = resolve_source("let x = const z");
        assert_eq!(errors.len(), 1, "should report exactly one unresolved name");
    }

    #[test]
    fn resolve_proc_params() {
        // `x` inside the body should resolve to the param `x`
        let (resolutions, errors, _typed_defs) = resolve_source("proc identity(x: Int) -> Int { x; }");
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
        assert!(
            !resolutions.is_empty(),
            "expected param resolution for x, got {}",
            resolutions.len()
        );
    }

    #[test]
    fn resolve_no_op_on_literal() {
        // a proc with only literals has no names → nothing to resolve
        let (resolutions, errors, _typed_defs) = resolve_source("proc answer() { 42; }");
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
        assert_eq!(
            resolutions.len(),
            0,
            "expected no resolutions for literal-only body"
        );
    }

    #[test]
    fn resolve_let_shadows_param() {
        // `let y = 2` in the body creates a new binding; `y` in the body
        // should resolve to it (not to the param `x`).
        let (resolutions, errors, _typed_defs) = resolve_source("proc double(x: Int) -> Int { let y = 2; y; }");
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
        assert!(
            !resolutions.is_empty(),
            "expected resolution for y, got {}",
            resolutions.len()
        );
    }

    #[test]
    fn resolve_missing_import() {
        // no file system during tests → ModuleNotFound
        let (_, errors, _typed_defs) = resolve_source("import foo");
        assert!(
            !errors.is_empty(),
            "import without file should report module not found"
        );
        assert!(
            matches!(errors[0].kind, ResolutionErrorKind::ModuleNotFound(_)),
            "expected ModuleNotFound, got {:?}",
            errors[0].kind
        );
    }
}

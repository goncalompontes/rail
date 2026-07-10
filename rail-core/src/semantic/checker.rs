//! The Rail type checker.
//!
//! Defines [`TypeChecker`] — the main struct that walks the AST after
//! name resolution and checks type consistency while producing HIR.
//!
//! The type system types ([`Ty`], [`TyKind`], [`TypeInterner`]) live in
//! [`super::type_builder`]; the error types ([`TypeError`],
//! [`TypeErrorKind`]) live in [`super::error`].

use std::collections::HashMap;
use std::path::PathBuf;

use bumpalo::Bump;

use lasso::Spur;
use chumsky::span::{SimpleSpan, Span};

use crate::{
    ast::{
        BinaryOp, BindingKind, Block, CompositeField, CompositeItem, Expr, ExprKind, FieldInit,
        FieldValue, InitExpr, InitKind, Literal, PathIdent, ProcDef, Program, ProgramItem, Stmt,
        Type, UnaryOp,
    },
    interner,
    parser::NodeId,
};

use super::hir::{HirBlock, HirExpr, HirExprKind, HirItem, HirProgram, HirStmt};
use super::ir::{BindingData, BindingTable, DefKind, ProcData, ProcId, ProcTable};
use super::resolution::{ModuleData, ResolvedDef};

use super::error::{TypeError, TypeErrorKind};
use super::type_builder::{Ty, TyKind, TypeInterner};

// ── Type checker ────────────────────────────────────────────

/// The type checker.
///
/// Construct one with [`TypeChecker::new`], passing the resolution map,
/// the module table, and a type arena. Then call
/// [`check_program`](TypeChecker::check_program) to run the check and
/// collect errors.
///
/// During checking the checker also produces a [`HirProgram`] containing
/// the fully typed HIR tree.
#[derive(Debug)]
pub struct TypeChecker<'bump, 'tcx> {
    resolutions: &'bump HashMap<NodeId, ResolvedDef>,
    modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
    errors: Vec<TypeError<'tcx>>,
    interner: TypeInterner<'tcx>,
    // Pre-interned primitive type handles for fast access.
    int_ty: Ty<'tcx>,
    float_ty: Ty<'tcx>,
    bool_ty: Ty<'tcx>,
    string_ty: Ty<'tcx>,
    char_ty: Ty<'tcx>,
    unit_ty: Ty<'tcx>,
    unknown_ty: Ty<'tcx>,

    // ── HIR-building state ──────────────────────────────────────
    /// Procedure table (keyed by `ProcId`).
    proc_table: ProcTable<'tcx>,
    /// Binding table (keyed by `BindingId`).
    binding_table: BindingTable<'tcx>,
    /// Startup blocks found during checking.
    startup_items: Vec<HirItem<'tcx>>,
    /// Typed definitions from the resolver (maps `NodeId` → `DefKind`).
    typed_defs: &'bump HashMap<NodeId, DefKind>,
    /// Local resolution overrides for foreign module bodies (stdlib files)
    /// that were not walked by the resolver.
    local_resolutions: HashMap<NodeId, ResolvedDef>,
}

impl<'bump, 'tcx> TypeChecker<'bump, 'tcx> {
    /// Create a new type checker from resolution map, module table, and type arena.
    pub fn new(
        resolutions: &'bump HashMap<NodeId, ResolvedDef>,
        modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
        ty_arena: &'tcx Bump,
        typed_defs: &'bump HashMap<NodeId, DefKind>,
    ) -> Self {
        let mut interner = TypeInterner::new(ty_arena);
        let int_ty = interner.intern(TyKind::Int);
        let float_ty = interner.intern(TyKind::Float);
        let bool_ty = interner.intern(TyKind::Bool);
        let string_ty = interner.intern(TyKind::String);
        let char_ty = interner.intern(TyKind::Char);
        let unit_ty = interner.intern(TyKind::Unit);
        let unknown_ty = interner.intern(TyKind::Unknown);
        TypeChecker {
            resolutions,
            modules,
            errors: Vec::new(),
            interner,
            int_ty,
            float_ty,
            bool_ty,
            string_ty,
            char_ty,
            unit_ty,
            unknown_ty,
            proc_table: ProcTable::new(),
            binding_table: BindingTable::new(),
            startup_items: Vec::new(),
            typed_defs,
            local_resolutions: HashMap::new(),
        }
    }

    /// Register proc definitions from a foreign (e.g. prelude) module.
    ///
    /// This processes proc items so they get `ProcData` entries in the
    /// checker's `proc_table`, making their signatures (params, return
    /// type, intrinsic annotation) available during main-program checking.
    ///
    /// Must be called before [`check_program`](Self::check_program).
    pub fn register_foreign_module(
        &mut self,
        program: &'bump Program<'bump>,
    ) {
        let mut decl_types: HashMap<NodeId, Ty<'tcx>> = HashMap::new();
        self.collect_declared_types(program, &mut decl_types);
        self.check_items(program.items, &mut decl_types);
    }

    /// Run the type checker on `program`.
    ///
    /// Returns all errors found and the produced [`HirProgram`]. When
    /// errors is empty, the program is guaranteed to be well-typed
    /// (modulo calls into imported modules whose signatures are
    /// unavailable, which are optimistically accepted).
    #[must_use]
    pub fn check_program(
        mut self,
        program: &'bump Program<'bump>,
    ) -> (Vec<TypeError<'tcx>>, HirProgram<'tcx>) {
        // Phase 1: collect type annotations for all top-level declarations
        // so that expression references see the declared types.
        let mut decl_types: HashMap<NodeId, Ty<'tcx>> = HashMap::new();
        self.collect_declared_types(program, &mut decl_types);

        // Phase 2: walk every item and check expressions / return types,
        // building HIR in the process.
        self.check_items(program.items, &mut decl_types);

        let errors = std::mem::take(&mut self.errors);
        let hir = HirProgram {
            proc_table: std::mem::take(&mut self.proc_table),
            binding_table: std::mem::take(&mut self.binding_table),
            startup_items: std::mem::take(&mut self.startup_items),
        };
        (errors, hir)
    }

    // ── helpers ─────────────────────────────────────────────────

    // ── phase 1: type annotation collection ─────────────────────

    fn collect_declared_types(
        &mut self,
        program: &'bump Program<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
        for item in program.items {
            match item {
                ProgramItem::Proc(proc) => {
                    for param in proc.params {
                        let ty = self.resolve_type_to_ty(&param.ty);
                        decl_types.insert(param.name.id, ty);
                    }
                }
                ProgramItem::Composite(comp) => {
                    for field in comp.fields {
                        let ty = self.resolve_type_to_ty(&field.ty);
                        decl_types.insert(field.name.id, ty);
                    }
                    for item in comp.items {
                        if let CompositeItem::Proc(proc) = item {
                            for param in proc.params {
                                let ty = self.resolve_type_to_ty(&param.ty);
                                decl_types.insert(param.name.id, ty);
                            }
                        }
                    }
                }
                ProgramItem::Binding(binding) => {
                    // Init bindings carry an explicit type annotation.
                    if let BindingKind::Init(init) = &binding.value {
                        let ty = self.resolve_type_to_ty(&init.ty);
                        decl_types.insert(binding.id, ty);
                    }
                }
                _ => {}
            }
        }
    }

    // ── phase 2: item checking ─────────────────────────────────

    fn check_items(
        &mut self,
        items: &'bump [ProgramItem<'bump>],
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
        for item in items {
            match item {
                ProgramItem::Proc(proc) => {
                    // Clone the outer environment into the proc scope.
                    // The proc body sees the types that are visible at
                    // module level plus its own parameters.
                    let mut local_types = decl_types.clone();
                    self.check_proc(proc, &mut local_types);
                }
                ProgramItem::Composite(comp) => {
                    for item in comp.items {
                        if let CompositeItem::Proc(proc) = item {
                            let mut local_types = decl_types.clone();
                            // Composite fields are in scope for method bodies.
                            for field in comp.fields {
                                let ty = self.resolve_type_to_ty(&field.ty);
                                local_types.insert(field.name.id, ty);
                            }
                            self.check_proc(proc, &mut local_types);
                        }
                    }
                }
                ProgramItem::Binding(binding) => {
                    match &binding.value {
                        BindingKind::Const(expr) => {
                            let val_hir = self.infer_expr(expr, decl_types);
                            let ty = val_hir.ty;
                            // Record the binding's type so later items
                            // can reference this binding.
                            decl_types.insert(binding.id, ty);
                            // Insert into binding_table.
                            self.binding_table.insert(
                                binding.name.name,
                                BindingData {
                                    name: binding.name.name,
                                    value: val_hir,
                                    ty,
                                },
                            );
                        }
                        BindingKind::Init(init) => {
                            let hir_expr = self.check_init_expr(init, decl_types);
                            let ty = hir_expr.ty;
                            decl_types.insert(binding.id, ty);
                            // Insert into binding_table.
                            self.binding_table.insert(
                                binding.name.name,
                                BindingData {
                                    name: binding.name.name,
                                    value: hir_expr,
                                    ty,
                                },
                            );
                        }
                    }
                }
                ProgramItem::Startup(block) => {
                    let mut local_types = decl_types.clone();
                    let (_, hir_block) = self.infer_block(block, &mut local_types);
                    self.startup_items.push(HirItem::Startup(hir_block));
                }
                ProgramItem::Route(def) => {
                    let mut local_types = decl_types.clone();
                    self.infer_block(def.body, &mut local_types);
                }
                ProgramItem::Automation(def) => {
                    let mut local_types = decl_types.clone();
                    self.infer_block(def.body, &mut local_types);
                }
                ProgramItem::Import(_) => {}
            }
        }
    }

    // ── procedure checking ─────────────────────────────────────

    /// Walk expressions to find path references to params and procs and
    /// create resolution entries for them (needed for foreign modules whose
    /// internal names are not in the global resolution map).
    fn resolve_foreign_refs(
        &mut self,
        body: &'bump Block<'bump>,
        param_ids: &HashMap<Spur, NodeId>,
    ) {
        fn walk_expr(resolver: &mut TypeChecker<'_, '_>, expr: &Expr<'_, SimpleSpan>, param_ids: &HashMap<Spur, NodeId>) {
            match &expr.kind {
                ExprKind::Path(path) => {
                    let name = path.segments[0].name;
                    let use_id = path.segments[0].id;
                    // Check if this is a param reference. Skip if the name
                    // is also a known proc (to avoid shadowing function
                    // calls like `speed(...)` where `speed` is both a param
                    // name and a free function).
                    if let Some(&def_id) = param_ids.get(&name) {
                        if resolver.proc_table.by_name(name).is_none() {
                            resolver.local_resolutions.insert(use_id, ResolvedDef::Param(def_id));
                        }
                    } else if resolver.proc_table.by_name(name).is_some() {
                        // Free function reference — skip adding a resolution.
                        // The inferred path will fall through to infer_path's
                        // default handling (Unknown type / Builtin DefKind).
                    }
                }
                ExprKind::Block(b) => {
                    for stmt in b.stmts {
                        walk_stmt(resolver, stmt, param_ids);
                    }
                    if let Some(tail) = &b.tail {
                        walk_expr(resolver, tail, param_ids);
                    }
                }
                ExprKind::Field { receiver, .. } => walk_expr(resolver, receiver, param_ids),
                ExprKind::Call { callee, args } | ExprKind::MethodCall { proc: callee, args, .. } => {
                    walk_expr(resolver, callee, param_ids);
                    for arg in *args {
                        walk_expr(resolver, arg, param_ids);
                    }
                }
                ExprKind::Binary { lhs, rhs, .. } => {
                    walk_expr(resolver, lhs, param_ids);
                    walk_expr(resolver, rhs, param_ids);
                }
                ExprKind::Unary { expr: inner, .. } => walk_expr(resolver, inner, param_ids),
                ExprKind::If { cond, then, else_ } => {
                    walk_expr(resolver, cond, param_ids);
                    walk_expr(resolver, then, param_ids);
                    if let Some(else_) = else_ {
                        walk_expr(resolver, else_, param_ids);
                    }
                }
                ExprKind::Paren(inner) => walk_expr(resolver, inner, param_ids),
                ExprKind::Lit(_) => {}
            }
        }
        fn walk_stmt(resolver: &mut TypeChecker<'_, '_>, stmt: &Stmt<'_, SimpleSpan>, param_ids: &HashMap<Spur, NodeId>) {
            match stmt {
                Stmt::Expr(expr) => walk_expr(resolver, expr, param_ids),
                Stmt::Block(b) => {
                    for s in b.stmts {
                        walk_stmt(resolver, s, param_ids);
                    }
                    if let Some(tail) = &b.tail {
                        walk_expr(resolver, tail, param_ids);
                    }
                }
                Stmt::Binding { value: expr, .. } => walk_expr(resolver, expr, param_ids),
                Stmt::Launch { call, .. } => {
                    walk_expr(resolver, call, param_ids);
                }
                Stmt::Fork { call, .. } => {
                    walk_expr(resolver, call, param_ids);
                }
                Stmt::Send { loco, call, .. } => {
                    walk_expr(resolver, loco, param_ids);
                    walk_expr(resolver, call, param_ids);
                }
            }
        }
        for stmt in body.stmts {
            walk_stmt(self, stmt, param_ids);
        }
    }

    fn check_proc(
        &mut self,
        proc: &'bump ProcDef<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
        // Clear local resolutions from previous procs and populate for this one.
        // For foreign modules (stdlib files), the resolver does not walk their
        // items, so param/proc references in the body have no resolution entries.
        self.local_resolutions.clear();
        let param_ids: HashMap<Spur, NodeId> = proc.params.iter().map(|p| (p.name.name, p.name.id)).collect();
        self.resolve_foreign_refs(proc.body, &param_ids);

        let (body_ty, body) = self.infer_block(proc.body, decl_types);

        match &proc.ret_ty {
            Some(ret_ty) => {
                let expected = self.resolve_type_annotation(ret_ty);
                if body_ty != expected {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::ReturnTypeMismatch {
                            proc_name: proc.name.name,
                            expected,
                            found: body_ty,
                        },
                        span: proc.name.span,
                    });
                }
            }
            None => {
                // When the body type is Unknown (e.g. because it calls
                // foreign module functions whose return type isn't tracked),
                // treat it as Unit rather than emitting a type error.
                if body_ty != self.unit_ty && !matches!(*body_ty, TyKind::Unknown) {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::MissingReturnAnnotation {
                            proc_name: proc.name.name,
                            found: body_ty,
                        },
                        span: proc.name.span,
                    });
                }
            }
        }

        // Build HIR for the proc definition and insert into proc_table.
        let params: Vec<(Spur, Ty<'tcx>)> = proc
            .params
            .iter()
            .map(|p| {
                let param_ty = decl_types
                    .get(&p.name.id)
                    .copied()
                    .unwrap_or(self.unknown_ty);
                (p.name.name, param_ty)
            })
            .collect();

        let ret_ty: Option<Ty<'tcx>> = proc
            .ret_ty
            .as_ref()
            .map(|rt| self.resolve_type_annotation(rt));

        self.proc_table.insert(
            proc.name.name,
            ProcData {
                name: proc.name.name,
                params,
                ret_ty,
                intrinsic: proc.intrinsic,
                body,
            },
        );
    }

    // ── type name resolution ───────────────────────────────────

    /// Convert a [`Type`] annotation to its interned [`Ty`], mapping
    /// well-known type names (Int, Float, Bool, String, Unit) to the
    /// corresponding [`TyKind`] variants and everything else to a
    /// [`TyKind::Composite`].
    fn resolve_type_to_ty(&mut self, ty: &Type<'bump>) -> Ty<'tcx> {
        let name = ty.path.segments[0].name;
        let name_str = interner::resolve(name);
        let kind = match name_str {
            "Int" => TyKind::Int,
            "Float" => TyKind::Float,
            "Bool" => TyKind::Bool,
            "String" => TyKind::String,
            "Void" => TyKind::Unit,
            _ => TyKind::Composite(name),
        };
        self.interner.intern(kind)
    }

    /// Resolve a type annotation, returning its interned [`Ty`].
    /// Produces [`UnknownTypeName`] error if the type was not resolved.
    fn resolve_type_annotation(&mut self, ty: &Type<'bump>) -> Ty<'tcx> {
        let name = ty.path.segments[0].name;
        let name_id = ty.path.segments[0].id;

        // Verify the type was resolved during name resolution.
        if self.resolutions.get(&name_id).is_none() {
            self.errors.push(TypeError {
                kind: TypeErrorKind::UnknownTypeName { name },
                span: ty.path.span,
            });
        }

        self.resolve_type_to_ty(ty)
    }

    // ── block/statement inference ──────────────────────────────

    /// Infer the type of a braced block, producing its HIR.
    ///
    /// The type of a block is the type of its last statement expression,
    /// or `Unit` if the block is empty or ends with a binding.
    fn infer_block(
        &mut self,
        block: &'bump Block<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> (Ty<'tcx>, HirBlock<'tcx>) {
        let mut last_ty = self.unit_ty;
        let mut stmts = Vec::new();
        for stmt in block.stmts {
            let (ty, hir_stmt) = self.check_stmt(stmt, decl_types);
            last_ty = ty;
            stmts.push(hir_stmt);
        }
        (last_ty, HirBlock { stmts, span: SimpleSpan::new((), 0..0) })
    }

    /// Check a single statement, returning its type and HIR.
    fn check_stmt(
        &mut self,
        stmt: &'bump Stmt<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> (Ty<'tcx>, HirStmt<'tcx>) {
        match stmt {
            Stmt::Expr(expr) => {
                let hir_expr = self.infer_expr(expr, decl_types);
                (hir_expr.ty, HirStmt::Expr(hir_expr))
            }
            Stmt::Block(inner_block) => {
                let (ty, hir_block) = self.infer_block(inner_block, decl_types);
                (ty, HirStmt::Block(hir_block))
            }
            Stmt::Binding { name, value, span } => {
                let val_hir = self.infer_expr(value, decl_types);
                // Record so subsequent statements can reference this binding.
                decl_types.insert(name.id, val_hir.ty);
                (
                    self.unit_ty,
                    HirStmt::Binding {
                        name: name.name,
                        value: val_hir,
                        span: *span,
                    },
                )
            }
            Stmt::Launch { call, .. } => {
                let ExprKind::Call { callee, args } = &call.kind else {
                    panic!("Launch statement must contain a Call expression");
                };
                let callee_hir = self.infer_expr(callee, decl_types);
                let mut arg_hirs = Vec::with_capacity(args.len());
                for arg in *args {
                    arg_hirs.push(self.infer_expr(arg, decl_types));
                }
                (
                    self.unit_ty,
                    HirStmt::Launch {
                        callee: callee_hir,
                        args: arg_hirs,
                    },
                )
            }
            Stmt::Fork { call, .. } => {
                let ExprKind::Call { callee, args } = &call.kind else {
                    panic!("Fork statement must contain a Call expression");
                };
                let callee_hir = self.infer_expr(callee, decl_types);
                let mut arg_hirs = Vec::with_capacity(args.len());
                for arg in *args {
                    arg_hirs.push(self.infer_expr(arg, decl_types));
                }
                (
                    self.unit_ty,
                    HirStmt::Fork {
                        callee: callee_hir,
                        args: arg_hirs,
                    },
                )
            }
            Stmt::Send { loco, call, .. } => {
                let loco_hir = self.infer_expr(loco, decl_types);
                let ExprKind::Call { callee, args } = &call.kind else {
                    panic!("Send statement must contain a Call expression");
                };
                let callee_hir = self.infer_expr(callee, decl_types);
                let mut arg_hirs = Vec::with_capacity(args.len());
                for arg in *args {
                    arg_hirs.push(self.infer_expr(arg, decl_types));
                }
                (
                    self.unit_ty,
                    HirStmt::Send {
                        loco: loco_hir,
                        callee: callee_hir,
                        args: arg_hirs,
                    },
                )
            }
        }
    }

    // ── expression inference ───────────────────────────────────

    /// Infer the type of an expression, pushing errors for any
    /// type violations found, and producing the corresponding HIR node.
    ///
    /// Returns the inferred [`HirExpr`] with its type embedded directly.
    fn infer_expr(
        &mut self,
        expr: &'bump Expr<'bump>,
        decl_types: &HashMap<NodeId, Ty<'tcx>>,
    ) -> HirExpr<'tcx> {
        match expr.kind {
            ExprKind::Lit(lit) => {
                let ty = match lit {
                    Literal::Int(_) => self.int_ty,
                    Literal::Float(_) => self.float_ty,
                    Literal::Bool(_) => self.bool_ty,
                    Literal::String(_) => self.string_ty,
                    Literal::Char(_) => self.char_ty,
                    Literal::Unit => self.unit_ty,
                };
                HirExpr {
                    kind: HirExprKind::Lit(lit.clone()),
                    ty,
                    span: expr.span,
                }
            }
            ExprKind::Path(path) => {
                let (ty, def_kind) = self.infer_path(path, decl_types);
                let name = path.segments[0].name;
                HirExpr {
                    kind: HirExprKind::Path(def_kind.unwrap_or(DefKind::Builtin), name),
                    ty,
                    span: expr.span,
                }
            }
            ExprKind::Block(block) => {
                let mut local_types = decl_types.clone();
                let (ty, hir_block) = self.infer_block(block, &mut local_types);
                HirExpr {
                    kind: HirExprKind::Block(hir_block),
                    ty,
                    span: expr.span,
                }
            }
            ExprKind::Binary { lhs, rhs, op } => {
                let lhs_expr = self.infer_expr(lhs, decl_types);
                let rhs_expr = self.infer_expr(rhs, decl_types);

                let expr_ty = match op {
                    BinaryOp::Eq | BinaryOp::Ne => {
                        if lhs_expr.ty != rhs_expr.ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: expr.span,
                            });
                        }
                        self.bool_ty
                    }

                    BinaryOp::Lt | BinaryOp::Gt | BinaryOp::Le | BinaryOp::Ge => {
                        if (lhs_expr.ty != self.int_ty && lhs_expr.ty != self.float_ty)
                            || lhs_expr.ty != rhs_expr.ty
                        {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: expr.span,
                            });
                        }
                        self.bool_ty
                    }

                    BinaryOp::Add | BinaryOp::Sub => {
                        if lhs_expr.ty != rhs_expr.ty
                            || (lhs_expr.ty != self.int_ty && lhs_expr.ty != self.float_ty)
                        {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: expr.span,
                            });
                        }
                        lhs_expr.ty
                    }

                    BinaryOp::Or | BinaryOp::And => {
                        if lhs_expr.ty != self.bool_ty || rhs_expr.ty != self.bool_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::BinaryOpType {
                                    op: *op,
                                    lhs: lhs_expr.ty,
                                    rhs: rhs_expr.ty,
                                },
                                span: expr.span,
                            });
                        }
                        self.bool_ty
                    }
                };

                HirExpr {
                    kind: HirExprKind::Binary {
                        op: *op,
                        lhs: Box::new(lhs_expr),
                        rhs: Box::new(rhs_expr),
                    },
                    ty: expr_ty,
                    span: expr.span,
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                let operand = self.infer_expr(inner, decl_types);

                let expr_ty = match op {
                    UnaryOp::Not => {
                        if operand.ty != self.bool_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::UnaryOpType {
                                    op: *op,
                                    found: operand.ty,
                                },
                                span: expr.span,
                            });
                        }
                        self.bool_ty
                    }
                    UnaryOp::Neg => {
                        if operand.ty != self.int_ty && operand.ty != self.float_ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::UnaryOpType {
                                    op: *op,
                                    found: operand.ty,
                                },
                                span: expr.span,
                            });
                        }
                        operand.ty
                    }
                };

                HirExpr {
                    kind: HirExprKind::Unary {
                        op: *op,
                        operand: Box::new(operand),
                    },
                    ty: expr_ty,
                    span: expr.span,
                }
            }
            ExprKind::If { cond, then, else_ } => {
                let cond_expr = self.infer_expr(cond, decl_types);
                if cond_expr.ty != self.bool_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::IfCondNotBool {
                            found: cond_expr.ty,
                        },
                        span: expr.span,
                    });
                }

                let then_expr = self.infer_expr(then, decl_types);

                let (ty, else_expr) = match else_ {
                    Some(else_expr) => {
                        let else_hir = self.infer_expr(else_expr, decl_types);
                        if then_expr.ty != else_hir.ty {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::IfBranchMismatch {
                                    then_ty: then_expr.ty,
                                    else_ty: else_hir.ty,
                                },
                                span: expr.span,
                            });
                        }
                        (then_expr.ty, Some(Box::new(else_hir)))
                    }
                    None => (self.unit_ty, None),
                };

                HirExpr {
                    kind: HirExprKind::If {
                        cond: Box::new(cond_expr),
                        then: Box::new(then_expr),
                        else_: else_expr,
                    },
                    ty,
                    span: expr.span,
                }
            }
            ExprKind::Call { callee, args } => {
                let callee_expr = self.infer_expr(callee, decl_types);

                let mut arg_exprs = Vec::with_capacity(args.len());
                if let ExprKind::Path(path) = callee.kind {
                    let use_id = path.segments[0].id;
                    let callee_name = path.segments[0].name;
                    let callee_resolution = self
                        .local_resolutions
                        .get(&use_id)
                        .or_else(|| self.resolutions.get(&use_id))
                        .copied();
                    // Look up the AST ProcDef for arg type checking.
                    // First try by NodeId (from the resolution entry), then
                    // by name only (fallback for foreign module calls).
                    let proc_def: Option<&ProcDef> = if let Some(pd) = callee_resolution
                        .and_then(|r| match r {
                            ResolvedDef::Proc(pid) => self.find_proc(pid, callee_name),
                            _ => None,
                        }) { Some(pd) } else {
                        // Fallback: search by name only (ignore NodeId).
                        let mut found = None;
                        for module in self.modules.values() {
                            for item in module.program.items {
                                match item {
                                    ProgramItem::Proc(p) if p.name.name == callee_name => {
                                        found = Some(*p);
                                    }
                                    ProgramItem::Composite(c) => {
                                        for ci in c.items {
                                            if let CompositeItem::Proc(p) = ci
                                                && p.name.name == callee_name
                                            {
                                                found = Some(*p);
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        found
                    };
                    if let Some(proc_def) = proc_def {
                        let expected = proc_def.params.len();
                        let found = args.len();
                        if expected != found {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::CallArgCount {
                                    name: proc_def.name.name,
                                    expected,
                                    found,
                                },
                                span: expr.span,
                            });
                        }

                        for (i, arg) in args.iter().enumerate() {
                            if i < proc_def.params.len() {
                                let expected_ty = self.resolve_type_to_ty(&proc_def.params[i].ty);
                                let arg_expr = self.infer_expr(arg, decl_types);
                                // Only report arg type mismatch when the
                                // actual type is known (not Unknown), to
                                // avoid false positives in foreign module
                                // method bodies where field access types
                                // are not resolved.
                                if arg_expr.ty != expected_ty
                                    && !matches!(*arg_expr.ty, TyKind::Unknown)
                                {
                                    self.errors.push(TypeError {
                                        kind: TypeErrorKind::CallArgType {
                                            index: i,
                                            expected: expected_ty,
                                            found: arg_expr.ty,
                                        },
                                        span: arg.span,
                                    });
                                }
                                arg_exprs.push(arg_expr);
                            } else {
                                let arg_expr = self.infer_expr(arg, decl_types);
                                arg_exprs.push(arg_expr);
                            }
                        }

                        let ty = match &proc_def.ret_ty {
                            Some(ret_ty) => self.resolve_type_to_ty(ret_ty),
                            None => self.unit_ty,
                        };
                        return HirExpr {
                            kind: HirExprKind::Call {
                                callee: Box::new(callee_expr),
                                args: arg_exprs,
                            },
                            ty,
                            span: expr.span,
                        };
                    }
                }

                if callee_expr.ty != self.unknown_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::NotCallable {
                            found: callee_expr.ty,
                        },
                        span: expr.span,
                    });
                }

                for arg in *args {
                    arg_exprs.push(self.infer_expr(arg, decl_types));
                }

                HirExpr {
                    kind: HirExprKind::Call {
                        callee: Box::new(callee_expr),
                        args: arg_exprs,
                    },
                    ty: self.unknown_ty,
                    span: expr.span,
                }
            }
            ExprKind::MethodCall {
                proc: callee,
                method,
                args,
            } => {
                let callee_expr = self.infer_expr(callee, decl_types);
                let mut arg_exprs = Vec::new();

                // Look up the method's return type and ProcId from the composite
                // type definition.
                let (ret_ty, method_id) =
                    if let TyKind::Composite(comp_name) = *callee_expr.ty {
                        let found = self.find_composite_method(comp_name, *method);
                        let ret_ty = found
                            .and_then(|proc_def| {
                                proc_def
                                    .ret_ty
                                    .as_ref()
                                    .map(|rt| self.resolve_type_to_ty(rt))
                            })
                            .unwrap_or(self.unit_ty);
                        let method_id = found
                            .and_then(|proc_def| {
                                self.typed_defs
                                    .get(&proc_def.id)
                                    .and_then(|dk| {
                                        if let DefKind::Proc(pid) = dk {
                                            Some(*pid)
                                        } else {
                                            None
                                        }
                                    })
                            })
                            .unwrap_or(/* placeholder — will fail at lowering */ {
                                // Allocate a dummy ProcId (won't be reached at runtime
                                // since this should never happen for well-typed code).
                                // SAFETY: well-typed programs always have method ProcIds.
                                ProcId::from(slotmap::KeyData::from_ffi(u64::MAX))
                            });
                        (ret_ty, method_id)
                    } else {
                        (self.unknown_ty, ProcId::from(slotmap::KeyData::from_ffi(u64::MAX)))
                    };

                for arg in *args {
                    arg_exprs.push(self.infer_expr(arg, decl_types));
                }
                HirExpr {
                    kind: HirExprKind::MethodCall {
                        callee: Box::new(callee_expr),
                        method: *method,
                        method_id,
                        args: arg_exprs,
                    },
                    ty: ret_ty,
                    span: expr.span,
                }
            }
            ExprKind::Field { receiver, name } => {
                let receiver_expr = self.infer_expr(receiver, decl_types);

                let is_primitive = matches!(
                    *receiver_expr.ty,
                    TyKind::Int
                        | TyKind::Float
                        | TyKind::Bool
                        | TyKind::String
                        | TyKind::Unit
                        | TyKind::Unknown
                        | TyKind::Never
                );
                if is_primitive {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::FieldAccessOnNonComposite {
                            found: receiver_expr.ty,
                            field_name: *name,
                        },
                        span: expr.span,
                    });
                }

                HirExpr {
                    kind: HirExprKind::Field {
                        receiver: Box::new(receiver_expr),
                        name: *name,
                    },
                    ty: self.unknown_ty,
                    span: expr.span,
                }
            }
            ExprKind::Paren(inner) => {
                let inner_expr = self.infer_expr(inner, decl_types);
                let ty = inner_expr.ty;
                HirExpr {
                    kind: HirExprKind::Paren(Box::new(inner_expr)),
                    ty,
                    span: expr.span,
                }
            }
        }
    }

    /// Check that an expression has an expected type, pushing a
    /// [`TypeMismatch`] error if it doesn't.
    #[allow(dead_code)]
    fn check_expr(
        &mut self,
        expr: &'bump Expr<'bump>,
        expected: Ty<'tcx>,
        decl_types: &HashMap<NodeId, Ty<'tcx>>,
    ) -> Result<HirExpr<'tcx>, ()> {
        let hir_expr = self.infer_expr(expr, decl_types);
        if hir_expr.ty == expected {
            Ok(hir_expr)
        } else {
            self.errors.push(TypeError {
                kind: TypeErrorKind::TypeMismatch {
                    expected,
                    found: hir_expr.ty,
                },
                span: expr.span,
            });
            Err(())
        }
    }

    fn infer_path(
        &mut self,
        path: &PathIdent<'bump>,
        decl_types: &HashMap<NodeId, Ty<'tcx>>,
    ) -> (Ty<'tcx>, Option<DefKind>) {
        // The resolver stores resolutions keyed by the *first segment's*
        // NodeId (path.segments[0].id), NOT path.id (which is a separate
        // NodeId for the PathIdent wrapper).
        let use_id = path.segments[0].id;
        // Look up the typed DefKind from the resolver's typed_defs map.
        // For imported items (e.g. prelude procs), the use-site NodeId
        // won't have a corresponding entry because those definitions were
        // parsed from a separate module with potentially overlapping NodeIds.
        // Fall back to looking up the proc by name from the proc_table.
        // Look up DefKind by name from the proc_table first. This is
        // collision-safe because we're matching by proc name, not NodeId.
        // The typed_defs map (keyed by NodeId) can produce wrong results
        // when NodeIds collide across separately-parsed modules (e.g.
        // prelude vs main program).
        // Check local_resolutions first (added for foreign module bodies
        // that the resolver did not walk), then fall back to the main
        // resolver's resolutions, then typed_defs.
        let resolution = self
            .local_resolutions
            .get(&use_id)
            .or_else(|| self.resolutions.get(&use_id));
        let mut def_kind = resolution.and_then(|resolved| match resolved {
            ResolvedDef::Proc(_) => {
                let name = path.segments[0].name;
                self.proc_table.by_name(name).map(DefKind::Proc)
            }
            _ => None,
        });
        // Fall back to typed_defs for non-proc definitions (bindings,
        // composites, etc.) that are only tracked by NodeId.
        if def_kind.is_none() {
            def_kind = self.typed_defs.get(&use_id).copied();
        }
        // Ultimate fallback: if no resolution found, check if the name
        // matches a known proc by scanning ALL registered procs in the
        // proc_table (avoids by_name collisions between prelude free
        // functions and composite methods with the same name).
        if def_kind.is_none() {
            let name = path.segments[0].name;
            // Scan the proc_table for a proc matching this name that has
            // an intrinsic attribute (preference for intrinsic procs over
            // composite methods with the same name).
            for (pid, pdata) in self.proc_table.iter() {
                if pdata.name == name && pdata.intrinsic.is_some() {
                    def_kind = Some(DefKind::Proc(pid));
                    break;
                }
            }
            // If no intrinsic proc found, try any proc with this name
            if def_kind.is_none() {
                for (pid, pdata) in self.proc_table.iter() {
                    if pdata.name == name {
                        def_kind = Some(DefKind::Proc(pid));
                        break;
                    }
                }
            }
        }
        let ty = match resolution {
            Some(def) => match def {
                ResolvedDef::Proc(_) | ResolvedDef::Composite(_) | ResolvedDef::State(_) => {
                    self.unknown_ty
                }
                ResolvedDef::Binding(def_id)
                | ResolvedDef::Param(def_id)
                | ResolvedDef::CompositeField(def_id) => {
                    decl_types.get(def_id).copied().unwrap_or(self.unknown_ty)
                }
                ResolvedDef::Builtin => {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::NameNotAnExpression { def: *def },
                        span: path.span,
                    });
                    self.unknown_ty
                }
            },
            None => self.unknown_ty,
        };
        (ty, def_kind)
    }

    // ── helpers ────────────────────────────────────────────────

    /// Search all modules (including composites inside them) for a
    /// `ProcDef` whose `id` matches `proc_id` and whose `name` matches
    /// `expected_name`. The name check prevents collisions when two
    /// separately-parsed modules (e.g. prelude and main program) happen
    /// to assign the same `NodeId` to different proc definitions.
    fn find_proc(
        &self,
        proc_id: NodeId,
        expected_name: Spur,
    ) -> Option<&'bump ProcDef<'bump>> {
        for module in self.modules.values() {
            for item in module.program.items {
                match item {
                    ProgramItem::Proc(proc) => {
                        if proc.id == proc_id && proc.name.name == expected_name {
                            return Some(proc);
                        }
                    }
                    ProgramItem::Composite(comp) => {
                        for item in comp.items {
                            if let CompositeItem::Proc(proc) = item
                                && proc.id == proc_id
                                && proc.name.name == expected_name
                            {
                                return Some(proc);
                            }
                        }
                    }
                    ProgramItem::Automation(_)
                    | ProgramItem::Binding(_)
                    | ProgramItem::Import(_)
                    | ProgramItem::Route(_)
                    | ProgramItem::Startup(_) => {}
                }
            }
        }
        None
    }

    /// Find the field list for a composite type by resolving the type annotation.
    fn find_composite_fields(&self, ty: &Type<'bump>) -> Option<&'bump [CompositeField<'bump>]> {
        let name = ty.path.segments[0].name;
        // Search all modules for a composite with this name.
        for module in self.modules.values() {
            for item in module.program.items {
                if let ProgramItem::Composite(comp) = item
                    && comp.name.name == name
                {
                    return Some(comp.fields);
                }
            }
        }
        None
    }

    /// Find a method (proc) by name within a composite type.
    fn find_composite_method(
        &self,
        comp_name: Spur,
        method_name: Spur,
    ) -> Option<&'bump ProcDef<'bump>> {
        for module in self.modules.values() {
            for item in module.program.items {
                if let ProgramItem::Composite(comp) = item
                    && comp.name.name == comp_name
                {
                    for item in comp.items {
                        if let CompositeItem::Proc(proc) = item
                            && proc.name.name == method_name
                        {
                            return Some(proc);
                        }
                    }
                }
            }
        }
        None
    }

    /// Type-check an `InitExpr` and produce the corresponding HIR.
    ///
    /// Handles both positional and named field initialization.
    /// Named fields are resolved to positional order using the
    /// composite's field declaration order.
    fn check_init_expr(
        &mut self,
        init: &'bump InitExpr<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) -> HirExpr<'tcx> {
        let ty = self.resolve_type_to_ty(&init.ty);

        // Look up the composite definition to get field order and types.
        let fields = self.find_composite_fields(&init.ty);

        match &init.kind {
            InitKind::Positional(args) => {
                // Check arg count matches field count.
                if let Some(expected_fields) = &fields
                    && args.len() != expected_fields.len()
                {
                    let name = init.ty.path.segments[0].name;
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::InitArgCount {
                            name,
                            expected: expected_fields.len(),
                            found: args.len(),
                        },
                        span: init.span,
                    });
                }

                // Type-check each arg against the corresponding field type.
                let hir_args: Vec<HirExpr<'tcx>> = args
                    .iter()
                    .enumerate()
                    .map(|(i, arg)| {
                        let hir_expr = self.infer_expr(arg, decl_types);
                        if let Some(expected_fields) = &fields
                            && i < expected_fields.len()
                        {
                            let field_ty = self.resolve_type_to_ty(&expected_fields[i].ty);
                            if hir_expr.ty != field_ty {
                                self.errors.push(TypeError {
                                    kind: TypeErrorKind::InitArgType {
                                        index: i,
                                        expected: field_ty,
                                        found: hir_expr.ty,
                                    },
                                    span: arg.span,
                                });
                            }
                        }
                        hir_expr
                    })
                    .collect();

                HirExpr {
                    kind: HirExprKind::MakeComposite { ty, args: hir_args },
                    ty,
                    span: init.span,
                }
            }
            InitKind::Named(init_fields) => {
                // Build a map: field_name -> field_value
                let mut field_map: HashMap<Spur, &FieldInit<'bump>> = HashMap::new();
                for field in *init_fields {
                    field_map.insert(field.name.name, field);
                }

                // Reorder according to composite declaration order.
                let hir_args: Vec<HirExpr<'tcx>> = if let Some(expected_fields) = &fields {
                    expected_fields
                        .iter()
                        .enumerate()
                        .map(|(i, expected_field)| {
                            let field_name = expected_field.name.name;
                            if let Some(field_init) = field_map.get(&field_name) {
                                match &field_init.value {
                                    FieldValue::Ref(ident) => {
                                        // Resolve the name reference through the resolution map.
                                        // `ident.id` is the NodeId of the *reference occurrence*,
                                        // but `decl_types` is keyed by the *definition's* NodeId.
                                        // The resolution map bridges this gap.
                                        let val_ty = self
                                            .resolutions
                                            .get(&ident.id)
                                            .and_then(|def| match def {
                                                ResolvedDef::Binding(def_id)
                                                | ResolvedDef::Param(def_id)
                                                | ResolvedDef::CompositeField(def_id) => {
                                                    decl_types.get(def_id).copied()
                                                }
                                                _ => None,
                                            })
                                            .unwrap_or(self.unknown_ty);
                                        // Check type matches field type.
                                        let field_ty = self.resolve_type_to_ty(&expected_field.ty);
                                        if val_ty != field_ty {
                                            self.errors.push(TypeError {
                                                kind: TypeErrorKind::InitArgType {
                                                    index: i,
                                                    expected: field_ty,
                                                    found: val_ty,
                                                },
                                                span: field_init.span,
                                            });
                                        }
                                        let field_def_kind = self
                                            .typed_defs
                                            .get(&ident.id)
                                            .copied()
                                            .unwrap_or(DefKind::Builtin);
                                        HirExpr {
                                            kind: HirExprKind::Path(field_def_kind, ident.name),
                                            ty: val_ty,
                                            span: ident.span,
                                        }
                                    }
                                    FieldValue::Inline(inner_init) => {
                                        // Recursive inline construction.
                                        self.check_init_expr(inner_init, decl_types)
                                    }
                                }
                            } else {
                                // Field not provided — error.
                                self.errors.push(TypeError {
                                    kind: TypeErrorKind::InitUnknownField { name: field_name },
                                    span: init.span,
                                });
                                // Return unknown-typed expression as placeholder.
                                HirExpr {
                                    kind: HirExprKind::Path(DefKind::Builtin, field_name),
                                    ty: self.unknown_ty,
                                    span: SimpleSpan::new((), 0..0),
                                }
                            }
                        })
                        .collect()
                } else {
                    vec![]
                };

                HirExpr {
                    kind: HirExprKind::MakeComposite { ty, args: hir_args },
                    ty,
                    span: init.span,
                }
            }
        }
    }
}

// ── Tests ───────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use crate::lexer::lex;
    use crate::parser::{self, ParseState};
    use crate::semantic::resolution::{ModuleData, Resolver};
    use bumpalo::Bump;
    use chumsky::Parser;
    use std::collections::{HashMap, HashSet};
    use std::path::Path;

    use super::super::hir::{HirExprKind, HirProgram, HirStmt};
    use super::super::ir::DefKind;
    use super::{TyKind, TypeChecker, TypeError, TypeErrorKind};
    use crate::ast::{BinaryOp, Literal, UnaryOp};

    /// Helper: parse Rail source, run name resolution, then type-check.
    ///
    /// The type arena is leaked to `'static` so the returned errors can
    /// outlive the arena without borrow-check issues.  This is acceptable
    /// in test code (the memory is reclaimed when the test process exits).
    fn type_check_source(source: &str) -> Vec<TypeError<'static>> {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);
        let program = match parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Ok(p) => p,
            Err(parse_errors) => {
                panic!("test source failed to parse: {source}\n{parse_errors:?}");
            }
        };

        let mut resolver = Resolver::new();
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, Path::new("."), &arena);
        assert!(
            errors.is_empty(),
            "test source had resolution errors: {errors:?}\n--- source ---\n{source}"
        );

        // Insert the main program into modules so the type checker can
        // validate calls between procs defined in the same file.
        modules.insert(
            Path::new(".").to_path_buf(),
            ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &typed_defs);
        let (errors, _hir) = checker.check_program(program);
        errors
    }

    /// Helper: parse Rail source, run name resolution, then type-check,
    /// returning both errors and the resulting HIR program.
    fn type_check_to_hir(source: &str) -> (Vec<TypeError<'static>>, HirProgram<'static>) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);
        let program = match parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Ok(p) => p,
            Err(parse_errors) => {
                panic!("test source failed to parse: {source}\n{parse_errors:?}");
            }
        };

        let mut resolver = Resolver::new();
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, Path::new("."), &arena);
        assert!(
            errors.is_empty(),
            "test source had resolution errors: {errors:?}\n--- source ---\n{source}"
        );

        // Insert the main program into modules so the type checker can
        // validate calls between procs defined in the same file.
        modules.insert(
            Path::new(".").to_path_buf(),
            ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &typed_defs);
        let (errors, hir) = checker.check_program(program);
        (errors, hir)
    }

    // ── HIR construction tests ───────────────────────────────────

    #[test]
    fn test_hir_literal_int() {
        let (_errors, hir) = type_check_to_hir("proc f() -> Int { 42; }");
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");
        assert!(proc_data.params.is_empty());
        assert!(
            proc_data.ret_ty.is_some(),
            "expected Int return type annotation "
        );

        // Body: single Lit(Int(42)) statement
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };
        assert!(matches!(&hir_expr.kind, HirExprKind::Lit(Literal::Int(42))));

        // The expression type should be Int
        assert_eq!(*hir_expr.ty, TyKind::Int);
    }

    #[test]
    fn test_hir_binding() {
        let (_errors, hir) = type_check_to_hir("let x = const 42 proc f() { x; }");
        // Binding x should be in the binding_table.
        let x_name = crate::interner::intern("x");
        assert!(
            hir.binding_table.by_name(x_name).is_some(),
            "expected binding x in binding_table"
        );
        // The proc should be in the proc_table.
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");
        assert!(proc_data.params.is_empty());
        assert!(proc_data.ret_ty.is_none(), "no return type annotation ");

        // Body: one statement referencing x via Path
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };
        // The Path should be a DefKind::Binding reference.
        assert!(
            matches!(&hir_expr.kind, HirExprKind::Path(DefKind::Binding(_), _)),
            "expected Path(Binding), got: {:?}",
            hir_expr.kind
        );
    }
    #[test]
    fn test_hir_binary() {
        let (_errors, hir) = type_check_to_hir("proc f() -> Int { 1 + 2; }");
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");
        assert!(proc_data.ret_ty.is_some());

        // Body: single Binary(Add) expression
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };

        match &hir_expr.kind {
            HirExprKind::Binary { op, lhs, rhs } => {
                assert_eq!(*op, BinaryOp::Add);

                // lhs = Lit(Int(1))
                assert!(matches!(&lhs.kind, HirExprKind::Lit(Literal::Int(1))));
                assert_eq!(*lhs.ty, TyKind::Int);

                // rhs = Lit(Int(2))
                assert!(matches!(&rhs.kind, HirExprKind::Lit(Literal::Int(2))));
                assert_eq!(*rhs.ty, TyKind::Int);

                // The binary expression overall type should be Int
                assert_eq!(*hir_expr.ty, TyKind::Int);
            }
            _ => panic!("expected Binary expr, got: {:?}", hir_expr.kind),
        }
    }

    #[test]
    fn test_hir_proc_params() {
        let (_errors, hir) = type_check_to_hir("proc f(x: Int, y: Bool) -> Int { x; }");
        assert_eq!(hir.proc_table.iter().count(), 1);

        let (_proc_id, proc_data) = hir.proc_table.iter().next().unwrap();
        assert_eq!(crate::interner::resolve(proc_data.name), "f");

        // Check parameter names and types
        assert_eq!(proc_data.params.len(), 2);
        assert_eq!(crate::interner::resolve(proc_data.params[0].0), "x");
        assert_eq!(*proc_data.params[0].1, TyKind::Int);

        assert_eq!(crate::interner::resolve(proc_data.params[1].0), "y");
        assert_eq!(*proc_data.params[1].1, TyKind::Bool);

        // Check return type
        assert!(proc_data.ret_ty.is_some());
        assert_eq!(*proc_data.ret_ty.unwrap(), TyKind::Int);

        // Body: single expression referencing x
        assert_eq!(proc_data.body.stmts.len(), 1);
        let HirStmt::Expr(hir_expr) = &proc_data.body.stmts[0] else {
            panic!("expected Expr stmt ");
        };
        // Param references become DefKind::Builtin (params don't have DefKind entries).
        assert!(
            matches!(&hir_expr.kind, HirExprKind::Path(..)),
            "expected Path, got: {:?}",
            hir_expr.kind
        );
        assert_eq!(*hir_expr.ty, TyKind::Int);
    }

    #[test]
    fn test_hir_empty() {
        let (_errors, hir) = type_check_to_hir("");
        assert_eq!(hir.proc_table.iter().count(), 0);
        assert_eq!(hir.binding_table.iter().count(), 0);
        assert_eq!(hir.startup_items.len(), 0);
    }

    // ── Success tests ────────────────────────────────────────────

    #[test]
    fn test_literal_int() {
        let errors = type_check_source("proc f() -> Int { 42; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_literal_bool() {
        let errors = type_check_source("proc f() -> Bool { true; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    /// Float literals are defined in the AST but not yet parsed.
    #[test]
    #[ignore = "Float literals not yet supported by the parser"]
    fn test_literal_float() {
        let errors = type_check_source("proc f() { 3.14; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_literal_string() {
        let errors = type_check_source(r#"proc f() -> String { "hi"; }"#);
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_add() {
        let errors = type_check_source("proc f() -> Int { 1 + 2; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_sub() {
        let errors = type_check_source("proc f() -> Int { 2 - 1; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_eq() {
        let errors = type_check_source("proc f() -> Bool { 1 == 2; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_and() {
        let errors = type_check_source("proc f() -> Bool { true and false; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_binary_or() {
        let errors = type_check_source("proc f() -> Bool { true or false; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_unary_not() {
        let errors = type_check_source("proc f() -> Bool { not true; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_unary_neg() {
        let errors = type_check_source("proc f() -> Int { -1; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_bool_then_int_else_int() {
        let errors = type_check_source("proc f() -> Int { if true { 1 } else { 2 } }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_no_else() {
        let errors = type_check_source("proc f() { if true { 1 } }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_block_last_expr() {
        let errors = type_check_source("proc f() -> Int { 42; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_block_empty() {
        let errors = type_check_source("proc f() { }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_return_int() {
        let errors = type_check_source("proc f() -> Int { 42; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_no_return_unit() {
        let errors = type_check_source("proc f() { }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_with_params() {
        let errors = type_check_source("proc f(x: Int, y: Int) -> Int { y; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_let_binding_int() {
        let errors = type_check_source("let x = const 42 proc f() -> Int { x; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_let_binding_bool() {
        let errors = type_check_source("let x = const true proc f() -> Bool { x; }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_proc_call_args_match() {
        let errors = type_check_source(
            "proc add(x: Int, y: Int) -> Int { x; y; } proc main() -> Int { add(1, 2); }",
        );
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_paren_expr() {
        let errors = type_check_source("proc f() -> Int { (42); }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    #[test]
    fn test_field_access_non_composite() {
        let errors = type_check_source("proc f() { 42.something; }");
        // Field access on Int produces FieldAccessOnNonComposite, but also
        // MissingReturnAnnotation since the block type is "Unknown".
        assert!(!errors.is_empty(), "expected type errors ");
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::FieldAccessOnNonComposite { .. })),
            "expected FieldAccessOnNonComposite, got: {errors:?}"
        );
    }

    #[test]
    fn test_nested_block_expr() {
        let errors = type_check_source("proc f() -> Int { { 42; } }");
        assert!(errors.is_empty(), "expected no errors: {errors:?}");
    }

    // ── Init expression tests ──────────────────────────────────────

    #[test]
    fn test_init_positional() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1, 2)
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_named() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let xv = const 1
            let yv = const 2
            let p = new Point { x: xv, y: yv }
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_named_reordered() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let yv = const 2
            let xv = const 1
            let p = new Point { y: yv, x: xv }
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_empty_composite() {
        let errors = type_check_source(
            "
            composite Empty { }
            let e = new Empty()
            proc f() { }
        ",
        );
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_init_arg_count_mismatch() {
        let errors = type_check_source(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1)
        ",
        );
        assert!(!errors.is_empty(), "expected InitArgCount error");
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::InitArgCount { .. }))
        );
    }

    // ── Failure tests ────────────────────────────────────────────

    #[test]
    fn test_binary_add_bool_int() {
        let errors = type_check_source("proc f() { true + 1; }");
        assert!(
            !errors.is_empty(),
            "expected BinaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::BinaryOpType {
                    op: BinaryOp::Add,
                    ..
                }
            )),
            "expected BinaryOpType(Add), got: {errors:?}"
        );
    }

    #[test]
    fn test_binary_and_int_int() {
        let errors = type_check_source("proc f() { 1 and 2; }");
        assert!(
            !errors.is_empty(),
            "expected BinaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::BinaryOpType {
                    op: BinaryOp::And,
                    ..
                }
            )),
            "expected BinaryOpType(And), got: {errors:?}"
        );
    }

    #[test]
    fn test_binary_eq_int_bool() {
        let errors = type_check_source("proc f() { 1 == true; }");
        assert!(
            !errors.is_empty(),
            "expected BinaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::BinaryOpType {
                    op: BinaryOp::Eq,
                    ..
                }
            )),
            "expected BinaryOpType(Eq), got: {errors:?}"
        );
    }

    #[test]
    fn test_unary_not_int() {
        let errors = type_check_source("proc f() { not 42; }");
        assert!(
            !errors.is_empty(),
            "expected UnaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::UnaryOpType {
                    op: UnaryOp::Not,
                    ..
                }
            )),
            "expected UnaryOpType(Not), got: {errors:?}"
        );
    }

    #[test]
    fn test_unary_neg_bool() {
        let errors = type_check_source("proc f() { -true; }");
        assert!(
            !errors.is_empty(),
            "expected UnaryOpType error but got none "
        );
        assert!(
            errors.iter().any(|e| matches!(
                e.kind,
                TypeErrorKind::UnaryOpType {
                    op: UnaryOp::Neg,
                    ..
                }
            )),
            "expected UnaryOpType(Neg), got: {errors:?}"
        );
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_cond_not_bool() {
        let errors = type_check_source("proc f() { if 1 { 2 } }");
        assert!(
            !errors.is_empty(),
            "expected IfCondNotBool error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::IfCondNotBool { .. })),
            "expected IfCondNotBool, got: {errors:?}"
        );
    }

    #[test]
    /// If-expressions are defined in the AST but not yet parsed.
    #[ignore = "If-expressions not yet supported by the parser "]
    fn test_if_branches_mismatch() {
        let errors = type_check_source("proc f() -> Int { if true { 1 } else { true } }");
        assert!(
            !errors.is_empty(),
            "expected IfBranchMismatch error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::IfBranchMismatch { .. })),
            "expected IfBranchMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn test_call_arg_count_mismatch() {
        let errors = type_check_source("proc f(x: Int) { } proc g() { f(1, 2); }");
        assert!(
            !errors.is_empty(),
            "expected CallArgCount error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::CallArgCount { .. })),
            "expected CallArgCount, got: {errors:?}"
        );
    }

    #[test]
    fn test_call_arg_type_mismatch() {
        let errors = type_check_source("proc f(x: Int) { } proc g() { f(true); }");
        assert!(
            !errors.is_empty(),
            "expected CallArgType error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::CallArgType { .. })),
            "expected CallArgType, got: {errors:?}"
        );
    }

    #[test]
    fn test_return_type_mismatch() {
        let errors = type_check_source("proc f() -> Int { true; }");
        assert!(
            !errors.is_empty(),
            "expected ReturnTypeMismatch error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::ReturnTypeMismatch { .. })),
            "expected ReturnTypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn test_return_type_missing_annotation() {
        let errors = type_check_source("proc f() { 42; }");
        assert!(
            !errors.is_empty(),
            "expected MissingReturnAnnotation error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::MissingReturnAnnotation { .. })),
            "expected MissingReturnAnnotation, got: {errors:?}"
        );
    }

    #[test]
    fn test_not_callable() {
        let errors = type_check_source("proc f() { let x = 42; x(); }");
        assert!(
            !errors.is_empty(),
            "expected NotCallable error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::NotCallable { .. })),
            "expected NotCallable, got: {errors:?}"
        );
    }

    #[test]
    fn test_type_as_expression() {
        let errors = type_check_source("proc f() { Int; }");
        assert!(
            !errors.is_empty(),
            "expected NameNotAnExpression error but got none "
        );
        assert!(
            errors
                .iter()
                .any(|e| matches!(e.kind, TypeErrorKind::NameNotAnExpression { .. })),
            "expected NameNotAnExpression, got: {errors:?}"
        );
    }

    #[test]
    #[should_panic(expected = "test source had resolution errors")]
    fn test_unknown_type() {
        // `Zzz` is not a known type — resolution catches it as UnresolvedName
        // before the type checker runs, which now triggers a panic.
        type_check_source("proc f(x: Zzz) {{ }}");
    }
}

//! A simple type checker for Rail programs.
//!
//! Walks the AST after name resolution and checks:
//!
//! - Expression type consistency (binary/unary operators)
//! - Return type annotations match the body type
//! - If-expression condition is `Bool`
//! - If-expression branches have matching types
//! - Call argument counts and types
//! - Field access on composite types
//!
//! The checker consumes the resolution map produced by [`Resolver`](crate::semantic::resolution::Resolver) and
//! the module table. It currently checks only the **main program** —
//! imported modules are only consulted to look up procedure signatures
//! for call-site checking.
//!
//! During type inference the checker also **produces HIR** — a flat,
//! owned representation of the checked program (see [`HirProgram`]).

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

use bumpalo::Bump;
use chumsky::span::{SimpleSpan, Span};
use lasso::Spur;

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
use super::ir::{
    BindingData, BindingTable, DefKind, ProcData, ProcTable,
};
use super::resolution::{ModuleData, ResolvedDef};

// ── Interned type system ─────────────────────────────────────

/// An interned type handle — a reference into the bump arena.
pub type Ty<'tcx> = &'tcx TyKind<'tcx>;

#[derive(Debug, Clone, PartialEq)]
pub enum TyKind<'tcx> {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Never,
    Unknown,
    FnDef {
        params: &'tcx [Ty<'tcx>],
        ret: Ty<'tcx>,
    },
    Composite(Spur),
}

impl fmt::Display for TyKind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TyKind::Int => write!(f, "Int"),
            TyKind::Float => write!(f, "Float"),
            TyKind::Bool => write!(f, "Bool"),
            TyKind::String => write!(f, "String"),
            TyKind::Unit => write!(f, "Unit"),
            TyKind::Never => write!(f, "Never"),
            TyKind::Unknown => write!(f, "Unknown"),
            TyKind::FnDef { params, ret } => {
                let params_str: Vec<String> = params
                    .iter()
                    .map(std::string::ToString::to_string)
                    .collect();
                write!(f, "Fn({}) -> {ret}", params_str.join(", "))
            }
            TyKind::Composite(name) => {
                write!(f, "{}", crate::interner::resolve(*name))
            }
        }
    }
}

/// Compute a hash for a [`TyKind`] for deduplication in the type interner.
fn hash_tykind(kind: &TyKind<'_>) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    std::mem::discriminant(kind).hash(&mut hasher);

    match kind {
        TyKind::FnDef { params, ret } => {
            for param in *params {
                hash_tykind(param).hash(&mut hasher);
            }
            hash_tykind(ret).hash(&mut hasher);
        }
        TyKind::Composite(name) => {
            name.hash(&mut hasher);
        }
        _ => {}
    }

    hasher.finish()
}

/// A hash-consing type interner backed by a bump arena.
///
/// Interns [`TyKind`] values into stable references, deduplicating
/// structurally identical types.
#[derive(Debug)]
pub struct TypeInterner<'tcx> {
    arena: &'tcx Bump,
    types: HashMap<u64, Ty<'tcx>>,
}

impl<'tcx> TypeInterner<'tcx> {
    pub fn new(arena: &'tcx Bump) -> Self {
        TypeInterner {
            arena,
            types: HashMap::new(),
        }
    }

    /// Intern a [`TyKind`], returning a stable reference.
    ///
    /// Deduplicates structurally identical types using the hash from
    /// [`hash_tykind`] and [`PartialEq`] for collision checking.
    pub fn intern(&mut self, kind: TyKind<'tcx>) -> Ty<'tcx> {
        let hash = hash_tykind(&kind);

        // Check for an existing matching type (hash collision guard).
        if let Some(existing) = self.types.get(&hash)
            && **existing == kind
        {
            return existing;
        }

        let ty: Ty<'tcx> = self.arena.alloc(kind);
        self.types.insert(hash, ty);
        ty
    }

    /// Intern each element of `kinds` and return a slice of the results.
    pub fn intern_slice(&mut self, kinds: &[TyKind<'tcx>]) -> &'tcx [Ty<'tcx>] {
        let tys: Vec<Ty<'tcx>> = kinds.iter().cloned().map(|k| self.intern(k)).collect();
        self.arena.alloc_slice_copy(&tys)
    }
}

// ── Error types ─────────────────────────────────────────────

/// A single type error found during type checking.
#[derive(Debug)]
pub struct TypeError<'tcx> {
    pub kind: TypeErrorKind<'tcx>,
    pub span: SimpleSpan,
}

impl fmt::Display for TypeError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            TypeErrorKind::TypeMismatch { expected, found } => {
                write!(f, "expected `{expected}`, found `{found}`")
            }
            TypeErrorKind::ReturnTypeMismatch {
                proc_name,
                expected,
                found,
            } => {
                write!(
                    f,
                    "proc `{}` expects return type `{expected}`, body produces `{found}`",
                    crate::interner::resolve(*proc_name)
                )
            }
            TypeErrorKind::MissingReturnAnnotation { proc_name, found } => {
                write!(
                    f,
                    "proc `{}` has no return type but body produces `{found}`",
                    crate::interner::resolve(*proc_name)
                )
            }
            TypeErrorKind::BinaryOpType { op, lhs, rhs } => {
                write!(f, "type error in `{op:?}`: lhs is `{lhs}`, rhs is `{rhs}`")
            }
            TypeErrorKind::UnaryOpType { op, found } => {
                write!(f, "type error in `{op:?}`: operand is `{found}`")
            }
            TypeErrorKind::IfCondNotBool { found } => {
                write!(f, "if condition must be `Bool`, found `{found}`")
            }
            TypeErrorKind::IfBranchMismatch { then_ty, else_ty } => {
                write!(f, "if branches mismatch: `{then_ty}` vs `{else_ty}`")
            }
            TypeErrorKind::CallArgCount {
                name,
                expected,
                found,
            } => {
                write!(
                    f,
                    "`{}` expects {expected} arguments, got {found}",
                    crate::interner::resolve(*name)
                )
            }
            TypeErrorKind::CallArgType {
                index: _,
                expected,
                found,
            } => {
                write!(
                    f,
                    "argument type mismatch: expected `{expected}`, found `{found}`"
                )
            }
            TypeErrorKind::NotCallable { found } => {
                write!(f, "cannot call value of type `{found}`")
            }
            TypeErrorKind::NameNotAnExpression { def: _ } => {
                write!(f, "name refers to a type, not a value")
            }
            TypeErrorKind::UnknownTypeName { name } => {
                write!(f, "unknown type `{}`", crate::interner::resolve(*name))
            }
            TypeErrorKind::FieldAccessOnNonComposite {
                found,
                field_name: _,
            } => {
                write!(f, "field access on `{found}`")
            }
            TypeErrorKind::InitArgCount {
                name,
                expected,
                found,
            } => {
                write!(
                    f,
                    "`{}` requires {expected} arguments, got {found}",
                    crate::interner::resolve(*name)
                )
            }
            TypeErrorKind::InitArgType {
                index,
                expected,
                found,
            } => {
                write!(
                    f,
                    "argument {index} type mismatch: expected `{expected}`, found `{found}`"
                )
            }
            TypeErrorKind::InitUnknownField { name } => {
                write!(f, "unknown field `{}`", crate::interner::resolve(*name))
            }
        }
    }
}

impl std::error::Error for TypeError<'_> {}

/// The specific kind of type error.
#[derive(Debug)]
pub enum TypeErrorKind<'tcx> {
    /// Expected one type but found another.
    TypeMismatch { expected: Ty<'tcx>, found: Ty<'tcx> },
    /// Procedure return type annotation does not match the body.
    ReturnTypeMismatch {
        proc_name: Spur,
        expected: Ty<'tcx>,
        found: Ty<'tcx>,
    },
    /// Procedure has no return type but the body produces a value.
    MissingReturnAnnotation { proc_name: Spur, found: Ty<'tcx> },
    /// Operand types are incompatible for a binary operator.
    BinaryOpType {
        op: BinaryOp,
        lhs: Ty<'tcx>,
        rhs: Ty<'tcx>,
    },
    /// Operand type is invalid for a unary operator.
    UnaryOpType { op: UnaryOp, found: Ty<'tcx> },
    /// The condition of an `if` is not `Bool`.
    IfCondNotBool { found: Ty<'tcx> },
    /// The then and else branches of an `if` have different types.
    IfBranchMismatch {
        then_ty: Ty<'tcx>,
        else_ty: Ty<'tcx>,
    },
    /// Wrong number of arguments in a call.
    CallArgCount {
        name: Spur,
        expected: usize,
        found: usize,
    },
    /// A specific argument has the wrong type.
    CallArgType {
        index: usize,
        expected: Ty<'tcx>,
        found: Ty<'tcx>,
    },
    /// Attempted to call something that is not callable.
    NotCallable { found: Ty<'tcx> },
    /// A name in expression position refers to a type, not a value.
    NameNotAnExpression { def: ResolvedDef },
    /// A type name could not be resolved.
    UnknownTypeName { name: Spur },
    /// Field access on a non-composite type.
    FieldAccessOnNonComposite { found: Ty<'tcx>, field_name: Spur },
    /// Wrong number of arguments to a composite constructor.
    InitArgCount {
        name: Spur,
        expected: usize,
        found: usize,
    },
    /// Argument type mismatch in a composite constructor.
    InitArgType {
        index: usize,
        expected: Ty<'tcx>,
        found: Ty<'tcx>,
    },
    /// Unknown field name in named initialization.
    InitUnknownField { name: Spur },
}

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
}

impl<'bump, 'tcx> TypeChecker<'bump, 'tcx> {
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
            unit_ty,
            unknown_ty,
            proc_table: ProcTable::new(),
            binding_table: BindingTable::new(),
            startup_items: Vec::new(),
            typed_defs,
        }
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
            proc_table: std::mem::replace(&mut self.proc_table, ProcTable::new()),
            binding_table: std::mem::replace(&mut self.binding_table, BindingTable::new()),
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
                ProgramItem::Import(_) => {}
            }
        }
    }

    // ── procedure checking ─────────────────────────────────────

    fn check_proc(
        &mut self,
        proc: &'bump ProcDef<'bump>,
        decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    ) {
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
                        span: SimpleSpan::new((), 0..0),
                    });
                }
            }
            None => {
                if body_ty != self.unit_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::MissingReturnAnnotation {
                            proc_name: proc.name.name,
                            found: body_ty,
                        },
                        span: SimpleSpan::new((), 0..0),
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
                span: SimpleSpan::new((), 0..0),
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
        (last_ty, HirBlock { stmts })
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
            Stmt::Binding { name, value, .. } => {
                let val_hir = self.infer_expr(value, decl_types);
                // Record so subsequent statements can reference this binding.
                decl_types.insert(name.id, val_hir.ty);
                (
                    self.unit_ty,
                    HirStmt::Binding {
                        name: name.name,
                        value: val_hir,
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
                    Literal::Unit => self.unit_ty,
                };
                HirExpr {
                    kind: HirExprKind::Lit(lit.clone()),
                    ty,
                }
            }
            ExprKind::Path(path) => {
                let (ty, def_kind) = self.infer_path(path, decl_types);
                let name = path.segments[0].name;
                HirExpr {
                    kind: HirExprKind::Path(def_kind.unwrap_or(DefKind::Builtin), name),
                    ty,
                }
            }
            ExprKind::Block(block) => {
                let mut local_types = decl_types.clone();
                let (ty, hir_block) = self.infer_block(block, &mut local_types);
                HirExpr {
                    kind: HirExprKind::Block(hir_block),
                    ty,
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
                                span: SimpleSpan::new((), 0..0),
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
                                span: SimpleSpan::new((), 0..0),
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
                                span: SimpleSpan::new((), 0..0),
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
                                span: SimpleSpan::new((), 0..0),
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
                                span: SimpleSpan::new((), 0..0),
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
                                span: SimpleSpan::new((), 0..0),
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
                }
            }
            ExprKind::If { cond, then, else_ } => {
                let cond_expr = self.infer_expr(cond, decl_types);
                if cond_expr.ty != self.bool_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::IfCondNotBool {
                            found: cond_expr.ty,
                        },
                        span: SimpleSpan::new((), 0..0),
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
                                span: SimpleSpan::new((), 0..0),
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
                }
            }
            ExprKind::Call { callee, args } => {
                let callee_expr = self.infer_expr(callee, decl_types);

                let mut arg_exprs = Vec::with_capacity(args.len());
                if let ExprKind::Path(path) = callee.kind {
                    let use_id = path.segments[0].id;
                    if let Some(ResolvedDef::Proc(proc_id)) = self.resolutions.get(&use_id)
                        && let Some(proc_def) = self.find_proc(*proc_id)
                    {
                        let expected = proc_def.params.len();
                        let found = args.len();
                        if expected != found {
                            self.errors.push(TypeError {
                                kind: TypeErrorKind::CallArgCount {
                                    name: proc_def.name.name,
                                    expected,
                                    found,
                                },
                                span: SimpleSpan::new((), 0..0),
                            });
                        }

                        for (i, arg) in args.iter().enumerate() {
                            if i < proc_def.params.len() {
                                let expected_ty = self.resolve_type_to_ty(&proc_def.params[i].ty);
                                let arg_expr = self.infer_expr(arg, decl_types);
                                if arg_expr.ty != expected_ty {
                                    self.errors.push(TypeError {
                                        kind: TypeErrorKind::CallArgType {
                                            index: i,
                                            expected: expected_ty,
                                            found: arg_expr.ty,
                                        },
                                        span: SimpleSpan::new((), 0..0),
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
                        };
                    }
                }

                if callee_expr.ty != self.unknown_ty {
                    self.errors.push(TypeError {
                        kind: TypeErrorKind::NotCallable {
                            found: callee_expr.ty,
                        },
                        span: SimpleSpan::new((), 0..0),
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
                }
            }
            ExprKind::MethodCall {
                callee,
                method,
                args,
            } => {
                let callee_expr = self.infer_expr(callee, decl_types);
                let mut arg_exprs = Vec::new();
                for arg in *args {
                    arg_exprs.push(self.infer_expr(arg, decl_types));
                }
                HirExpr {
                    kind: HirExprKind::MethodCall {
                        callee: Box::new(callee_expr),
                        method: *method,
                        args: arg_exprs,
                    },
                    ty: self.unknown_ty,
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
                        span: SimpleSpan::new((), 0..0),
                    });
                }

                HirExpr {
                    kind: HirExprKind::Field {
                        receiver: Box::new(receiver_expr),
                        name: *name,
                    },
                    ty: self.unknown_ty,
                }
            }
            ExprKind::Paren(inner) => {
                let inner_expr = self.infer_expr(inner, decl_types);
                let ty = inner_expr.ty;
                HirExpr {
                    kind: HirExprKind::Paren(Box::new(inner_expr)),
                    ty,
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
                span: SimpleSpan::new((), 0..0),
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
        let def_kind = self.typed_defs.get(&use_id).copied();
        let ty = match self.resolutions.get(&use_id) {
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
                        span: SimpleSpan::new((), 0..0),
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
    /// `ProcDef` whose `id` matches `proc_id`.
    fn find_proc(&self, proc_id: NodeId) -> Option<&'bump ProcDef<'bump>> {
        for module in self.modules.values() {
            for item in module.program.items {
                match item {
                    ProgramItem::Proc(proc) => {
                        if proc.id == proc_id {
                            return Some(proc);
                        }
                    }
                    ProgramItem::Composite(comp) => {
                        for item in comp.items {
                            if let CompositeItem::Proc(proc) = item
                                && proc.id == proc_id
                            {
                                return Some(proc);
                            }
                        }
                    }
                    ProgramItem::Import(_) | ProgramItem::Binding(_) | ProgramItem::Startup(_) => {}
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

    use super::*;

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
        let (resolutions, mut modules, errors, _typed_defs) =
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
        let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &_typed_defs);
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
        let (resolutions, mut modules, errors, _typed_defs) =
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
        let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &_typed_defs);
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
        assert!(proc_data.ret_ty.is_some(), "expected Int return type annotation ");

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
        assert!(hir.binding_table.by_name(x_name).is_some(), "expected binding x in binding_table");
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

    /// String literals are defined in the AST but not yet parsed.
    #[test]
    #[ignore = "String literals not yet supported by the parser"]
    fn test_literal_string() {
        let errors = type_check_source(r#"proc f() { "hi"; }"#);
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

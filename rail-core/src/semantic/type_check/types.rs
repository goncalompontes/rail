//! Interned types and error types for the type checker.

use std::collections::HashMap;
use std::fmt;

use bumpalo::Bump;
use chumsky::span::SimpleSpan;
use lasso::Spur;

use crate::ast::{BinaryOp, UnaryOp};
use crate::interner;

use crate::semantic::resolution::ResolvedDef;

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
                write!(f, "{}", interner::resolve(*name))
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
            // Type mismatch related errors
            TypeErrorKind::TypeMismatch { .. }
            | TypeErrorKind::ReturnTypeMismatch { .. }
            | TypeErrorKind::MissingReturnAnnotation { .. }
            | TypeErrorKind::BinaryOpType { .. }
            | TypeErrorKind::UnaryOpType { .. }
            | TypeErrorKind::IfCondNotBool { .. }
            | TypeErrorKind::IfBranchMismatch { .. }
            | TypeErrorKind::NameNotAnExpression { .. }
            | TypeErrorKind::UnknownTypeName { .. }
            | TypeErrorKind::FieldAccessOnNonComposite { .. } => {
                fmt_type_mismatch(f, &self.kind)
            }
            // Call-related errors
            TypeErrorKind::CallArgCount { .. }
            | TypeErrorKind::CallArgType { .. }
            | TypeErrorKind::NotCallable { .. } => fmt_call_error(f, &self.kind),
            // Init-related errors
            TypeErrorKind::InitArgCount { .. }
            | TypeErrorKind::InitArgType { .. }
            | TypeErrorKind::InitUnknownField { .. } => fmt_init_error(f, &self.kind),
        }
    }
}

// ── Display helper functions ─────────────────────────────────

/// Format type-mismatch related errors.
fn fmt_type_mismatch(f: &mut fmt::Formatter<'_>, kind: &TypeErrorKind<'_>) -> fmt::Result {
    match kind {
        TypeErrorKind::TypeMismatch { expected, found } => {
            write!(f, "expected `{expected}`, found `{found}`")
        }
        TypeErrorKind::ReturnTypeMismatch {
            proc_name,
            expected,
            found,
        } => write!(
            f,
            "proc `{}` expects return type `{expected}`, body produces `{found}`",
            interner::resolve(*proc_name)
        ),
        TypeErrorKind::MissingReturnAnnotation { proc_name, found } => write!(
            f,
            "proc `{}` has no return type but body produces `{found}`",
            interner::resolve(*proc_name)
        ),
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
        TypeErrorKind::NameNotAnExpression { def: _ } => {
            write!(f, "name refers to a type, not a value")
        }
        TypeErrorKind::UnknownTypeName { name } => {
            write!(f, "unknown type `{}`", interner::resolve(*name))
        }
        TypeErrorKind::FieldAccessOnNonComposite {
            found,
            field_name: _,
        } => write!(f, "field access on `{found}`"),
        _ => unreachable!(),
    }
}

/// Format call-related errors.
fn fmt_call_error(f: &mut fmt::Formatter<'_>, kind: &TypeErrorKind<'_>) -> fmt::Result {
    match kind {
        TypeErrorKind::CallArgCount {
            name,
            expected,
            found,
        } => write!(
            f,
            "`{}` expects {expected} arguments, got {found}",
            interner::resolve(*name)
        ),
        TypeErrorKind::CallArgType {
            index: _,
            expected,
            found,
        } => write!(
            f,
            "argument type mismatch: expected `{expected}`, found `{found}`"
        ),
        TypeErrorKind::NotCallable { found } => {
            write!(f, "cannot call value of type `{found}`")
        }
        _ => unreachable!(),
    }
}

/// Format init-related errors.
fn fmt_init_error(f: &mut fmt::Formatter<'_>, kind: &TypeErrorKind<'_>) -> fmt::Result {
    match kind {
        TypeErrorKind::InitArgCount {
            name,
            expected,
            found,
        } => write!(
            f,
            "`{}` requires {expected} arguments, got {found}",
            interner::resolve(*name)
        ),
        TypeErrorKind::InitArgType {
            index,
            expected,
            found,
        } => write!(
            f,
            "argument {index} type mismatch: expected `{expected}`, found `{found}`"
        ),
        TypeErrorKind::InitUnknownField { name } => {
            write!(f, "unknown field `{}`", interner::resolve(*name))
        }
        _ => unreachable!(),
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

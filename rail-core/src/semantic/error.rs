//! Type error types for Rail programs.
//!
//! Defines [`TypeError`] and [`TypeErrorKind`] used by
//! [`super::checker::TypeChecker`] to report type violations.

use std::fmt;

use chumsky::span::SimpleSpan;
use lasso::Spur;

use crate::ast::{BinaryOp, UnaryOp};

use super::resolution::ResolvedDef;
use super::type_builder::Ty;

// ── Error types ─────────────────────────────────────────────

/// A single type error found during type checking.
#[derive(Debug, Clone)]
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
            TypeErrorKind::UnknownIntrinsic { name } => {
                write!(
                    f,
                    "unknown intrinsic `{}`",
                    crate::interner::resolve(*name)
                )
            }
        }
    }
}

impl std::error::Error for TypeError<'_> {}

/// The specific kind of type error.
#[derive(Debug, Clone)]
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
    /// An `@intrinsic("name")` annotation references a name that is not
    /// recognized by the compiler.
    UnknownIntrinsic { name: Spur },
}

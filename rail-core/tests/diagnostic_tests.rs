//! Integration tests for the `Diagnostic` type and its `From` impls.
//!
//! Verifies that every error type in the compiler pipeline converts into a
//! `Diagnostic` with a non-empty message and appropriate content.

mod helpers;

use rail_core::diagnostic::Diagnostic;
use rail_core::semantic::error::{TypeError, TypeErrorKind};
use rail_core::semantic::resolution_error::{ResolutionError, ResolutionErrorKind};
use rail_core::semantic::type_builder::{Ty, TyKind};
use rail_core::optimizer::types::{LowerError, LowerErrorKind};

/// Allocate a [`Ty`] from a [`TyKind`] by leaking a box.
/// Required because `Ty<'tcx>` is a reference into a bump arena;
/// for test-only construction we leak a heap allocation.
fn make_ty(kind: TyKind<'static>) -> Ty<'static> {
    Box::leak(Box::new(kind))
}

#[test]
fn test_diagnostic_from_resolution_error() {
    let err = ResolutionError {
        kind: ResolutionErrorKind::UnresolvedName(rail_core::interner::intern("foo")),
        span: (0..3).into(),
    };
    let diag: Diagnostic = err.into();
    assert!(!diag.message.is_empty(), "message should not be empty");
}

#[test]
fn test_diagnostic_from_type_error() {
    let err = TypeError {
        kind: TypeErrorKind::TypeMismatch {
            expected: make_ty(TyKind::Int),
            found: make_ty(TyKind::Bool),
        },
        span: (0..5).into(),
    };
    let diag: Diagnostic = err.into();
    assert!(diag.message.contains("Int"), "should mention Int type");
    assert!(diag.message.contains("Bool"), "should mention Bool type");
}

#[test]
fn test_diagnostic_from_lower_error() {
    let err = LowerError {
        kind: LowerErrorKind::UnresolvedName(rail_core::interner::intern("bar")),
        span: Some((0..3).into()),
    };
    let diag: Diagnostic = err.into();
    assert!(!diag.message.is_empty());
    assert!(diag.message.contains("bar"), "should mention the name");
}

#[test]
fn test_diagnostic_from_lex_error() {
    use rail_core::lexer::{LexError, LexErrorKind};
    let err = LexError {
        kind: LexErrorKind::InvalidCharacter,
        span: (0..1).into(),
    };
    let diag: Diagnostic = err.into();
    assert!(!diag.message.is_empty(), "message should not be empty");
}

//! Integration tests for `TypeErrorKind` Display output.
//!
//! Tests every variant of [`TypeErrorKind`] that contains user-facing text
//! to ensure the Display impl produces a readable message mentioning the
//! expected types, names, and counts.

use rail_core::ast::BinaryOp;
use rail_core::interner::intern;
use rail_core::semantic::error::{TypeError, TypeErrorKind};
use rail_core::semantic::type_builder::{Ty, TyKind};

/// Allocate a [`Ty`] from a [`TyKind`] by leaking a box.
/// Required because `Ty<'tcx>` is a reference into a bump arena;
/// for test-only construction we leak a heap allocation.
fn make_ty(kind: TyKind<'static>) -> Ty<'static> {
    Box::leak(Box::new(kind))
}

/// Helper to create a `TypeError` from a kind with a dummy span.
fn make_error(kind: TypeErrorKind<'static>) -> TypeError<'static> {
    TypeError {
        kind,
        span: (0..1).into(),
    }
}

#[test]
fn test_type_mismatch_display() {
    let e = make_error(TypeErrorKind::TypeMismatch {
        expected: make_ty(TyKind::Int),
        found: make_ty(TyKind::Bool),
    });
    let s = e.to_string();
    assert!(s.contains("Int"), "should mention expected Int: {s}");
    assert!(s.contains("Bool"), "should mention found Bool: {s}");
}

#[test]
fn test_return_type_mismatch_display() {
    let e = make_error(TypeErrorKind::ReturnTypeMismatch {
        proc_name: intern("foo"),
        expected: make_ty(TyKind::Int),
        found: make_ty(TyKind::Bool),
    });
    let s = e.to_string();
    assert!(s.contains("foo"), "should mention proc name: {s}");
    assert!(s.contains("Int"), "should mention expected type: {s}");
}

#[test]
fn test_missing_return_annotation_display() {
    let e = make_error(TypeErrorKind::MissingReturnAnnotation {
        proc_name: intern("bar"),
        found: make_ty(TyKind::Int),
    });
    let s = e.to_string();
    assert!(s.contains("bar"), "should mention proc name: {s}");
}

#[test]
fn test_binary_op_type_display() {
    let e = make_error(TypeErrorKind::BinaryOpType {
        op: BinaryOp::Add,
        lhs: make_ty(TyKind::Int),
        rhs: make_ty(TyKind::Bool),
    });
    let s = e.to_string();
    assert!(s.contains("Add"), "should mention op: {s}");
}

#[test]
fn test_if_cond_not_bool_display() {
    let e = make_error(TypeErrorKind::IfCondNotBool {
        found: make_ty(TyKind::Int),
    });
    let s = e.to_string();
    assert!(s.contains("Int"), "should mention type: {s}");
}

#[test]
fn test_call_arg_count_display() {
    let e = make_error(TypeErrorKind::CallArgCount {
        name: intern("foo"),
        expected: 2,
        found: 3,
    });
    let s = e.to_string();
    assert!(s.contains("3"), "should mention found count: {s}");
    assert!(s.contains("2"), "should mention expected count: {s}");
}

#[test]
fn test_not_callable_display() {
    let e = make_error(TypeErrorKind::NotCallable {
        found: make_ty(TyKind::Int),
    });
    let s = e.to_string();
    assert!(s.contains("Int"), "should mention type: {s}");
}

#[test]
fn test_unknown_type_name_display() {
    let e = make_error(TypeErrorKind::UnknownTypeName {
        name: intern("FooBar"),
    });
    let s = e.to_string();
    assert!(s.contains("FooBar"), "should mention name: {s}");
}

#[test]
fn test_init_arg_count_display() {
    let e = make_error(TypeErrorKind::InitArgCount {
        name: intern("Point"),
        expected: 2,
        found: 1,
    });
    let s = e.to_string();
    assert!(s.contains("Point"), "should mention type name: {s}");
    assert!(s.contains("1"), "should mention found: {s}");
}

#[test]
fn test_unknown_intrinsic_display() {
    let e = make_error(TypeErrorKind::UnknownIntrinsic {
        name: intern("foobar"),
    });
    let s = e.to_string();
    assert!(s.contains("foobar"), "should mention intrinsic name: {s}");
}

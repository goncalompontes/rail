//! Extended session integration tests.
//!
//! Tests the full compilation pipeline (parse → resolve → type-check)
//! via the public `Session::compile` API.

mod helpers;

/// Helper: compile source and assert success, returning the output.
fn compile_ok(source: &str) -> rail_core::semantic::session::CompileOutput<'static, 'static> {
    let result = helpers::compile_source(source);
    result.expect("compile should succeed")
}

/// Compiling an empty startup block should succeed.
#[test]
fn test_session_extended_empty_startup() {
    let output = compile_ok("startup { }");
    assert!(
        output.hir.startup_items.len() >= 1,
        "expected at least one startup item"
    );
}

/// Compiling a proc with a call should succeed.
#[test]
fn test_session_extended_proc_call() {
    let _output = compile_ok("proc foo() { } startup { foo(); }");
}

/// Compiling a proc with parameters and a call should succeed.
#[test]
fn test_session_extended_proc_with_params() {
    let _output = compile_ok("proc add(a: Int, b: Int) -> Int { a + b; } startup { add(1, 2); }");
}

/// Compiling let bindings should succeed.
#[test]
fn test_session_extended_let_binding() {
    let _output = compile_ok("let x = const 42 startup { }");
}

/// Invalid syntax should produce a compile error.
#[test]
fn test_session_extended_parse_error() {
    let result = helpers::compile_source("totally invalid syntax @@@");
    assert!(result.is_err(), "expected compile error for invalid syntax");
    let err = result.unwrap_err();
    match &err {
        rail_core::semantic::session::CompileError::Resolution(errors) => {
            assert!(!errors.is_empty(), "expected at least one resolution error");
            // The parse error should be wrapped as a ResolutionErrorKind::ParseError
            assert!(
                errors
                    .iter()
                    .any(|e| matches!(e.kind, rail_core::semantic::resolution_error::ResolutionErrorKind::ParseError(..))),
                "expected at least one ParseError, got: {errors:?}"
            );
        }
        other => {
            panic!("expected Resolution error wrapping ParseError, got: {other:?}");
        }
    }
}

/// Unresolved name should produce a compile error.
#[test]
fn test_session_extended_unresolved_name() {
    let result = helpers::compile_source("proc foo() { undefined(); }");
    assert!(result.is_err(), "expected compile error for unresolved name");
    match result.err().unwrap() {
        rail_core::semantic::session::CompileError::Resolution(errors) => {
            assert!(!errors.is_empty(), "expected at least one resolution error");
            assert!(
                matches!(
                    errors[0].kind,
                    rail_core::semantic::resolution_error::ResolutionErrorKind::UnresolvedName(_)
                ),
                "expected UnresolvedName, got {:?}",
                errors[0].kind
            );
        }
        _ => panic!("expected Resolution error"),
    }
}

/// Type mismatch should produce a type error.
#[test]
fn test_session_extended_type_error() {
    let result = helpers::compile_source("proc foo() -> Int { true; }");
    assert!(result.is_err(), "expected compile error for type mismatch");
    match result.err().unwrap() {
        rail_core::semantic::session::CompileError::TypeCheck(errors) => {
            assert!(!errors.is_empty(), "expected at least one type error");
        }
        _ => panic!("expected TypeCheck error"),
    }
}

/// Compiling a proc with a binding and a call should succeed.
#[test]
fn test_compile_binding_and_call() {
    let _output = helpers::compile_source(
        "proc add(a: Int, b: Int) -> Int { a + b; } startup { add(1, 2); }",
    )
    .expect("compile should succeed");
}

/// CompileError display should not be empty for resolution errors.
#[test]
fn test_compile_error_display() {
    let result = helpers::compile_source("proc foo() { bar(); }");
    assert!(result.is_err());
    let err = result.unwrap_err();
    let display = err.to_string();
    assert!(
        !display.is_empty(),
        "CompileError display should not be empty"
    );
}

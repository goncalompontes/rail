//! Integration tests for import loading via `Session::compile`.
//!
//! These tests exercise the module resolution path end-to-end through the
//! public API. (Unit tests for the internal `parse_file` live in the
//! import_loader module itself, since that function is `pub(crate)`.)

mod helpers;

use rail_core::semantic::resolution_error::ResolutionErrorKind;

/// Importing a non-existent module should produce a `ModuleNotFound` error.
#[test]
fn test_import_nonexistent_module() {
    let result = helpers::compile_source("import does_not_exist");
    assert!(result.is_err(), "expected compile error for missing module");
    let err = result.unwrap_err();
    match &err {
        rail_core::semantic::session::CompileError::Resolution(errors) => {
            assert!(!errors.is_empty(), "expected at least one resolution error");
            assert!(
                errors.iter().any(|e| matches!(
                    e.kind,
                    ResolutionErrorKind::ModuleNotFound(_)
                )),
                "expected at least one ModuleNotFound, got: {errors:?}"
            );
        }
        other => {
            panic!("expected Resolution error, got: {other:?}");
        }
    }
}

/// A top-level `let` binding should compile without errors.
#[test]
fn test_import_toplevel_let() {
    let result = helpers::compile_source("let x = const 42");
    assert!(result.is_ok(), "compile failed: {:?}", result.err());
}

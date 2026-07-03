//! Render tests for railc diagnostics.
//!
//! Tests that the rendering utilities are accessible and produce
//! output for various diagnostic types without panicking.

use rail_core::diagnostic::Diagnostic;
use rail_core::semantic::resolution_error::{ResolutionError, ResolutionErrorKind};

/// Constructing a Diagnostic from a ResolutionError should not panic.
#[test]
fn test_diagnostic_from_resolution_error() {
    let err = ResolutionError {
        kind: ResolutionErrorKind::UnresolvedName(
            rail_core::interner::intern("test_name"),
        ),
        span: (0..5).into(),
    };
    let diag = Diagnostic::from(err);
    assert!(
        !diag.message.is_empty(),
        "diagnostic message should not be empty"
    );
    assert!(
        diag.span.start <= diag.span.end,
        "span should be valid: {:?}",
        diag.span
    );
}

/// Constructing a Diagnostic from a ModuleNotFound error should work.
#[test]
fn test_diagnostic_from_module_not_found() {
    let err = ResolutionError {
        kind: ResolutionErrorKind::ModuleNotFound(
            std::path::PathBuf::from("missing.rail"),
        ),
        span: (0..0).into(),
    };
    let diag = Diagnostic::from(err);
    assert!(
        diag.message.contains("missing"),
        "diagnostic should mention the missing module: {}",
        diag.message
    );
}

/// Constructing a Diagnostic from a PrivateImport error should work.
#[test]
fn test_diagnostic_from_private_import() {
    let err = ResolutionError {
        kind: ResolutionErrorKind::PrivateImport(
            rail_core::interner::intern("hidden_name"),
        ),
        span: (10..20).into(),
    };
    let diag = Diagnostic::from(err);
    assert!(
        diag.message.contains("hidden"),
        "diagnostic should mention the private name: {}",
        diag.message
    );
    // The span from the ResolutionError should be preserved
    assert_eq!(diag.span.start, 10);
    assert_eq!(diag.span.end, 20);
}

/// Constructing a Diagnostic directly from fields should work.
#[test]
fn test_diagnostic_construction() {
    let diag = rail_core::diagnostic::Diagnostic {
        message: "test message".to_string(),
        span: (0..5).into(),
        notes: vec![],
    };
    assert_eq!(diag.message, "test message");
    assert_eq!(diag.span, 0..5);
}

/// Rendering should not panic when given valid input.
#[test]
fn test_render_diagnostics_no_panic() {
    let diag = Diagnostic {
        message: "test error".to_string(),
        span: (0..5).into(),
        notes: vec![],
    };
    let source = "let x = const 42";

    // render_diagnostics writes to stderr — catch_unwind to verify it doesn't panic
    let result = std::panic::catch_unwind(|| {
        railc::render::render_diagnostics(source, &[diag]);
    });
    assert!(result.is_ok(), "render_diagnostics should not panic");
}

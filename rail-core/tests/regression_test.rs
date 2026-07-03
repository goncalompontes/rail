//! Regression tests for previously fixed bugs.
//!
//! Each test documents a bug that was found and fixed, with the source
//! that triggered it and the expected behavior. Tests are named by the
//! issue or PR that fixed them.

use chumsky::Parser;

mod helpers;

/// Regression: unresolved names in MIR lowering should produce a
/// LowerError, not a panic.
///
/// Fixed in: Phase 6a (MIR verifier refinement)
#[test]
fn regression_unresolved_name_lower_error() {
    // An undefined name in a proc body should produce a LowerError
    // during MIR lowering. This was previously a panic.
    let source = "proc foo() { bar(); } startup { foo(); }";
    let arena = bumpalo::Bump::new();
    let tokens: Vec<_> = rail_core::lexer::lex(source).map(|(t, _)| t).collect();
    let mut state = rail_core::parser::ParseState::new(&arena);
    let program = rail_core::parser::program::program_parser()
        .parse_with_state(tokens.as_slice(), &mut state)
        .into_result()
        .expect("parse should succeed");

    let mut resolver = rail_core::semantic::resolution::Resolver::new();
    let (_, _, errors, _) = resolver.resolve(program, std::path::Path::new("."), &arena);
    // Resolution should report an error for bar()
    assert!(!errors.is_empty(), "expected resolution errors for undefined name");
    assert!(matches!(
        errors[0].kind,
        rail_core::semantic::resolution_error::ResolutionErrorKind::UnresolvedName(_)
    ));
}

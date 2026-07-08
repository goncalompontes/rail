//! Shared test helpers for E2E integration tests.
//!
//! These helpers compile Rail source and inspect EXRAIL output.

use bumpalo::Bump;
use rail_core::codegen::exrail::ir::{ExrailProgram, Inst};
use rail_core::semantic::session::Session;

/// Compile a Rail source string into an `ExrailProgram`.
///
/// Creates a temporary directory, writes `source` to `main.rail`,
/// runs the full compiler pipeline, and returns the generated EXRAIL
/// program. The temp directory is cleaned up before returning.
pub fn compile_rail(source: &str, test_name: &str) -> ExrailProgram {
    let tmp = std::env::temp_dir().join(format!("rail-e2e-{test_name}"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("failed to create temp directory");

    let main_path = tmp.join("main.rail");
    std::fs::write(&main_path, source).expect("failed to write main.rail");

    let arena = Bump::new();
    let mut session = Session::new();
    let result = session.compile(&tmp, &arena);

    // Clean up temp directory before extracting result so we don't leak on panic.
    let _ = std::fs::remove_dir_all(&tmp);

    let output = result.expect("compilation should succeed");
    output.exrail
}

/// Check whether an EXRAIL program contains a specific instruction in any
/// sequence body.
#[must_use]
pub fn assert_exrail_contains(program: &ExrailProgram, expected: &Inst) -> bool {
    program
        .sequences
        .iter()
        .any(|seq| seq.body.contains(expected))
}

/// Assert that a named sequence contains exactly the expected instructions in order.
/// Currently unused but ready for use once `WAIT`/`FOLLOW` sequences are generated.
#[expect(dead_code)]
#[must_use]
pub fn assert_exrail_sequence(program: &ExrailProgram, name: &str, expected: &[Inst]) -> bool {
    program
        .sequences
        .iter()
        .any(|seq| seq.name.as_deref() == Some(name) && seq.body.as_slice() == expected)
}

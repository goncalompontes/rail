//! Integration tests for Phase 18: Intrinsic Emission Wiring.
//!
//! These tests exercise the full compiler pipeline end-to-end:
//! 1. Parse `main.rail` with `import prelude::*`
//! 2. Resolve `throw`/`close` from the embedded prelude
//! 3. Type-check, lower to MIR with `Op::IntrinsicCall`
//! 4. Lower EXRAIL codegen producing `Inst::Throw`/`Inst::Close`
//!
//! Each test creates a temporary directory with a `main.rail` file,
//! runs `Session::compile`, and verifies the EXRAIL output.

use bumpalo::Bump;
use rail_core::codegen::exrail::ir::{ExrailProgram, Inst};
use rail_core::codegen::exrail::TurnoutId;
use rail_core::semantic::session::{CompileOutput, Session};

/// Run the full compiler pipeline on `source` written to a temp directory.
///
/// The callback receives the [`CompileOutput`] while the arena is still alive.
fn with_compiled_rail(
    source: &str,
    test_name: &str,
    f: impl FnOnce(&CompileOutput<'_, '_>),
) {
    let tmp = std::env::temp_dir().join(format!("rail-intrinsic-{test_name}"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("failed to create temp directory");

    let main_path = tmp.join("main.rail");
    std::fs::write(&main_path, source).expect("failed to write main.rail");

    let arena = Bump::new();
    let mut session = Session::new();
    let result = session.compile(&tmp, &arena);

    // Clean up temp directory before assertions so we don't leak on panic.
    let _ = std::fs::remove_dir_all(&tmp);

    let output = result.expect("compilation should succeed");
    f(&output);
}

/// Helper: check if an EXRAIL program contains a specific instruction in any
/// sequence body.
fn program_contains_inst(program: &ExrailProgram, target: &Inst) -> bool {
    program
        .sequences
        .iter()
        .any(|seq| seq.body.contains(target))
}

// ---------------------------------------------------------------------------
// throw(1) end‑to‑end
// ---------------------------------------------------------------------------

#[test]
fn test_intrinsic_throw_end_to_end() {
    with_compiled_rail(
        r#"
import prelude::*

pub proc main() {
    throw(1);
}
"#,
        "throw",
        |output| {
            assert!(
                !output.exrail.sequences.is_empty(),
                "EXRAIL program should contain at least one sequence"
            );

            let expected = Inst::Throw(TurnoutId::from(1u32));
            assert!(
                program_contains_inst(&output.exrail, &expected),
                "EXRAIL program should contain Inst::Throw(TurnoutId(1)),\n  got sequences: {:#?}",
                output.exrail.sequences,
            );
        },
    );
}

// ---------------------------------------------------------------------------
// close(2) end‑to‑end
// ---------------------------------------------------------------------------

#[test]
fn test_intrinsic_close_end_to_end() {
    with_compiled_rail(
        r#"
import prelude::*

pub proc main() {
    close(2);
}
"#,
        "close",
        |output| {
            assert!(
                !output.exrail.sequences.is_empty(),
                "EXRAIL program should contain at least one sequence"
            );

            let expected = Inst::Close(TurnoutId::from(2u32));
            assert!(
                program_contains_inst(&output.exrail, &expected),
                "EXRAIL program should contain Inst::Close(TurnoutId(2)),\n  got sequences: {:#?}",
                output.exrail.sequences,
            );
        },
    );
}

// ---------------------------------------------------------------------------
// throw + close in the same proc end‑to‑end
// ---------------------------------------------------------------------------

#[test]
fn test_intrinsic_throw_and_close_end_to_end() {
    with_compiled_rail(
        r#"
import prelude::*

pub proc main() {
    throw(3);
    close(4);
}
"#,
        "throw_and_close",
        |output| {
            assert!(
                !output.exrail.sequences.is_empty(),
                "EXRAIL program should contain at least one sequence"
            );

            let expected_throw = Inst::Throw(TurnoutId::from(3u32));
            assert!(
                program_contains_inst(&output.exrail, &expected_throw),
                "EXRAIL program should contain Inst::Throw(TurnoutId(3)),\n  got sequences: {:#?}",
                output.exrail.sequences,
            );

            let expected_close = Inst::Close(TurnoutId::from(4u32));
            assert!(
                program_contains_inst(&output.exrail, &expected_close),
                "EXRAIL program should contain Inst::Close(TurnoutId(4)),\n  got sequences: {:#?}",
                output.exrail.sequences,
            );
        },
    );
}

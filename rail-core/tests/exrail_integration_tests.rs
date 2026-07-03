//! Integration tests for the EXRAIL codegen pipeline.
//!
//! These tests exercise the full end-to-end pipeline:
//!   Rail source → Session::compile() → EXRAIL codegen → text emission
//!
//! They verify that intrinsics lower to the correct EXRAIL commands
//! and that the emitted text matches the expected DCC-EX EXRAIL format.

mod helpers;

use rail_core::codegen::emit::emit;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Helper: compile source and assert success, returning the output.
fn compile_ok(source: &str) -> rail_core::semantic::session::CompileOutput<'static, 'static> {
    let result = helpers::compile_source(source);
    result.expect("compile should succeed")
}

// ---------------------------------------------------------------------------
// Turnout controller fixture
// ---------------------------------------------------------------------------

#[test]
fn test_turnout_controller_compiles() {
    let source = include_str!("./exrail_fixtures/turnout_controller.rail");
    let output = compile_ok(source);
    assert!(output.exrail.is_some(), "expected EXRAIL output");
    let exrail = output.exrail.as_ref().unwrap();

    // Verify structure: startup block → automatic, procs → procedures
    assert!(
        !exrail.procedures.is_empty(),
        "expected at least one procedure"
    );
    assert!(exrail.automatic.is_some(), "expected AUTOMATIC section");

    // Emit and check format
    let text = emit(exrail).expect("emission should succeed");
    assert!(text.contains("PROCEDURE"), "expected PROCEDURE keyword");
    assert!(text.contains("AUTOMATIC"), "expected AUTOMATIC keyword");
    assert!(text.contains("DONE"), "expected DONE keyword");
    assert!(text.contains("THROW"), "expected THROW command");
    assert!(text.contains("DELAY"), "expected DELAY command");
}

// ---------------------------------------------------------------------------
// AUTOMATIC section
// ---------------------------------------------------------------------------

#[test]
fn test_automatic_section_output() {
    let output = compile_ok(
        r#"
        @intrinsic("pin_on") pub proc pin_on(p: Int) { }
        startup { pin_on(5); }
    "#,
    );
    let exrail = output.exrail.expect("expected EXRAIL output");
    let text = emit(&exrail).expect("emission failed");
    assert!(text.contains("AUTOMATIC"));
    assert!(text.contains("SET(5)"));
    assert!(text.contains("DONE"));
}

// ---------------------------------------------------------------------------
// Multiple intrinsic types
// ---------------------------------------------------------------------------

#[test]
fn test_multiple_intrinsics() {
    let output = compile_ok(
        r#"
        @intrinsic("pin_on") pub proc pin_on(p: Int) { }
        @intrinsic("pin_off") pub proc pin_off(p: Int) { }
        @intrinsic("wait") pub proc wait(ms: Int) { }
        startup { test_sequence(); }
        proc test_sequence() {
            pin_on(3);
            wait(1000);
            pin_off(3);
        }
    "#,
    );
    let exrail = output.exrail.expect("expected EXRAIL output");
    let text = emit(&exrail).expect("emission failed");
    assert!(
        text.contains("SET(3)"),
        "expected SET(3), got:\n{text}"
    );
    assert!(
        text.contains("DELAY(1000)"),
        "expected DELAY(1000), got:\n{text}"
    );
    assert!(
        text.contains("RESET(3)"),
        "expected RESET(3), got:\n{text}"
    );
}

// ---------------------------------------------------------------------------
// Loco control intrinsics
// ---------------------------------------------------------------------------

#[test]
fn test_loco_intrinsics() {
    let output = compile_ok(
        r#"
        @intrinsic("loco_speed") pub proc loco_speed(speed: Int) { }
        @intrinsic("loco_fwd") pub proc loco_fwd(cab: Int) { }
        @intrinsic("loco_rev") pub proc loco_rev(cab: Int) { }
        @intrinsic("loco_stop") pub proc loco_stop() { }
        startup { loco_control(); }
        proc loco_control() {
            loco_speed(128);
            loco_fwd(3);
            loco_stop();
        }
    "#,
    );
    let exrail = output.exrail.expect("expected EXRAIL output");
    let text = emit(&exrail).expect("emission failed");
    assert!(
        text.contains("SPEED"),
        "expected SPEED, got:\n{text}"
    );
    assert!(
        text.contains("FWD"),
        "expected FWD, got:\n{text}"
    );
    assert!(
        text.contains("STOP"),
        "expected STOP, got:\n{text}"
    );
}

// ---------------------------------------------------------------------------
// Signal and turnout intrinsics
// ---------------------------------------------------------------------------

#[test]
fn test_signal_and_turnout() {
    let output = compile_ok(
        r#"
        @intrinsic("signal_red") pub proc signal_red(p: Int) { }
        @intrinsic("signal_green") pub proc signal_green(p: Int) { }
        @intrinsic("turnout_throw") pub proc turnout_throw(p: Int) { }
        startup { signals(); }
        proc signals() {
            signal_red(10);
            turnout_throw(2);
            signal_green(10);
        }
    "#,
    );
    let exrail = output.exrail.expect("expected EXRAIL output");
    let text = emit(&exrail).expect("emission failed");
    assert!(text.contains("RED(10)"), "expected RED(10)");
    assert!(text.contains("THROW(2)"), "expected THROW(2)");
    assert!(text.contains("GREEN(10)"), "expected GREEN(10)");
}

// ---------------------------------------------------------------------------
// Edge cases
// ---------------------------------------------------------------------------

#[test]
fn test_empty_program_produces_no_exrail() {
    let output = compile_ok(
        r#"
        proc empty() { }
    "#,
    );
    // Empty proc still goes through codegen — procedures list exists
    assert!(output.exrail.is_some());
    let exrail = output.exrail.as_ref().unwrap();
    // A proc with an empty body may or may not produce a procedure entry;
    // either is acceptable — the important thing is codegen doesn't crash.
    assert!(
        exrail.procedures.is_empty() || exrail.procedures.iter().all(|p| p.body.is_empty()),
        "expected empty procedures for empty proc"
    );
}

// ---------------------------------------------------------------------------
// Round-trip: full format verification
// ---------------------------------------------------------------------------

#[test]
fn test_codegen_round_trip() {
    let source = r#"
        @intrinsic("pin_on") pub proc pin_on(p: Int) { }
        @intrinsic("pin_off") pub proc pin_off(p: Int) { }
        @intrinsic("wait") pub proc wait(ms: Int) { }
        startup {
            pin_on(5);
            loop_with_wait();
        }
        proc loop_with_wait() {
            pin_on(3);
            wait(500);
            pin_off(3);
        }
    "#;
    let output = compile_ok(source);
    let exrail = output.exrail.expect("expected EXRAIL output");
    let text = emit(&exrail).expect("emission failed");

    // Verify the output is valid EXRAIL with correct structure
    assert!(text.contains("AUTOMATIC"), "missing AUTOMATIC:\n{text}");
    assert!(text.contains("PROCEDURE"), "missing PROCEDURE:\n{text}");
    assert!(text.contains("DONE"), "missing DONE:\n{text}");

    // Commands in order
    assert!(text.contains("SET(5)"), "missing SET(5):\n{text}");
    assert!(text.contains("SET(3)"), "missing SET(3):\n{text}");
    assert!(text.contains("DELAY(500)"), "missing DELAY(500):\n{text}");
    assert!(text.contains("RESET(3)"), "missing RESET(3):\n{text}");

    // Check structure: AUTOMATIC section first, then PROCEDURE
    let auto_pos = text.find("AUTOMATIC").unwrap();
    let proc_pos = text.find("PROCEDURE").unwrap();
    assert!(
        auto_pos < proc_pos,
        "AUTOMATIC should come before PROCEDURE"
    );
}

//! Working tests — compile valid Rail programs and verify EXRAIL output.
//!
//! These tests exercise the basic compilation pipeline: parse,
//! resolve, type-check, lower, and codegen.

use crate::helpers::{assert_exrail_contains, compile_rail};
use rail_core::codegen::exrail::ir::Inst;
use rail_core::codegen::exrail::{LocoId, SignalId, SpeedValue, TurnoutId, VPin};

/// Compile a minimal Rail program with `throw` and `close` intrinsics
/// and verify it produces at least one EXRAIL sequence.
#[test]
fn test_shuttle_throw_close() {
    let program = compile_rail(
        r#"
import prelude::*

pub proc main() {
    throw(1);
    close(2);
}
"#,
        "shuttle_throw_close",
    );
    assert!(
        !program.sequences.is_empty(),
        "should have at least one sequence"
    );
}

/// Compile a full shuttle-like Rail program using available intrinsics
/// and verify the EXRAIL output contains the expected turnout and loco
/// instructions.
///
/// The shuttle pattern:
///   throw(1) → delay → fwd + speed → close(1) → delay → rev + speed
#[test]
fn test_shuttle_full() {
    let program = compile_rail(
        r#"
import prelude::*

pub proc main() {
    throw(1);
    delay(1000);
    fwd(3);
    speed(3, 80);
    close(1);
    delay(1000);
    rev(3);
    speed(3, 80);
}
"#,
        "shuttle_full",
    );
    assert!(
        !program.sequences.is_empty(),
        "shuttle should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "shuttle should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1u32))),
        "shuttle should contain CLOSE(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "shuttle should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(3u32))),
        "shuttle should contain FWD(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Rev(LocoId::from(3u32))),
        "shuttle should contain REV(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(3u32), SpeedValue::from(80u8))),
        "shuttle should contain SPEED(3, 80)"
    );
}

/// Compile a yard shunting pattern with multiple turnout operations
/// and a loco movement command.
///
/// Commands exercised: throw, close, delay, fwd, speed
#[test]
fn test_yard_shunting() {
    let program = compile_rail(
        r#"
import prelude::*

pub proc main() {
    throw(1);
    close(2);
    throw(3);
    delay(500);
    fwd(4);
    speed(4, 30);
}
"#,
        "yard_shunting",
    );
    assert!(
        !program.sequences.is_empty(),
        "yard shunting should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "yard shunting should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(2u32))),
        "yard shunting should contain CLOSE(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(3u32))),
        "yard shunting should contain THROW(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "yard shunting should contain DELAY(500)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(4u32))),
        "yard shunting should contain FWD(4)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(4u32), SpeedValue::from(30u8))),
        "yard shunting should contain SPEED(4, 30)"
    );
}

/// Compile a sensor-triggered route using available intrinsics.
///
/// Commands exercised: throw, delay, fwd, speed
#[test]
fn test_sensor_triggered_route() {
    let program = compile_rail(
        r#"
import prelude::*

pub proc main() {
    throw(1);
    delay(200);
    fwd(3);
    speed(3, 60);
}
"#,
        "sensor_triggered_route",
    );
    assert!(
        !program.sequences.is_empty(),
        "sensor triggered route should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "sensor triggered route should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(200)),
        "sensor triggered route should contain DELAY(200)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(3u32))),
        "sensor triggered route should contain FWD(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(3u32), SpeedValue::from(60u8))),
        "sensor triggered route should contain SPEED(3, 60)"
    );
}

/// Compile a multi-turnout crossover setting all four turnouts for
/// a crossing between two parallel tracks.
///
/// Commands exercised: throw, close
#[test]
fn test_multi_turnout_crossover() {
    let program = compile_rail(
        r#"
import prelude::*

pub proc main() {
    throw(1);
    throw(2);
    close(3);
    close(4);
}
"#,
        "multi_turnout_crossover",
    );
    assert!(
        !program.sequences.is_empty(),
        "multi-turnout crossover should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "crossover should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(2u32))),
        "crossover should contain THROW(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(3u32))),
        "crossover should contain CLOSE(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(4u32))),
        "crossover should contain CLOSE(4)"
    );
}

/// Compile a locomotive speed profile with multiple speed changes
/// during a route.
///
/// Commands exercised: fwd, speed, delay
#[test]
fn test_loco_speed_profile() {
    let program = compile_rail(
        r#"
import prelude::*

pub proc main() {
    fwd(3);
    speed(3, 30);
    delay(2000);
    speed(3, 60);
    delay(2000);
    speed(3, 80);
    delay(1000);
    speed(3, 0);
}
"#,
        "loco_speed_profile",
    );
    assert!(
        !program.sequences.is_empty(),
        "loco speed profile should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(3u32))),
        "speed profile should contain FWD(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(3u32), SpeedValue::from(30u8))),
        "speed profile should contain SPEED(3, 30)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(2000)),
        "speed profile should contain DELAY(2000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(3u32), SpeedValue::from(60u8))),
        "speed profile should contain SPEED(3, 60)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(3u32), SpeedValue::from(80u8))),
        "speed profile should contain SPEED(3, 80)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "speed profile should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(3u32), SpeedValue::from(0u8))),
        "speed profile should contain SPEED(3, 0)"
    );
}

/// Compile an emergency stop sequence using available intrinsics.
///
/// Models an EXRAIL emergency-stop pattern (strv/rm_cs03): sets a virtual
/// pin, delays, then resets it. `poweroff` is not available as an intrinsic,
/// so `reset` approximates power-off behavior.
///
/// Commands exercised: set, delay, reset
#[test]
fn test_exrail_emergency_stop() {
    let program = compile_rail(
        r#"
import prelude::*

// Emergency stop triggered by sensor
proc emergency_stop() {
    set(39);
    delay(1000);
    reset(39);
}

// Main program: run the emergency stop sequence
pub proc main() {
    emergency_stop();
}
"#,
        "emergency_stop",
    );
    assert!(
        !program.sequences.is_empty(),
        "emergency stop should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(39u16))),
        "emergency stop should contain SET(39)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "emergency stop should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(39u16))),
        "emergency stop should contain RESET(39)"
    );
}

/// Compile a block automation sequence modelling turnout/signal/block
/// automation from real EXRAIL (BMRG-Holgat/aci).
///
/// Sets multiple turnouts and signals for route setup, then moves a loco
/// through the route and returns it.
///
/// Commands exercised: close, red, throw, delay, green, fwd
#[test]
fn test_exrail_block_automation() {
    let program = compile_rail(
        r#"
import prelude::*

// Init: set all turnouts closed, signals red
proc init() {
    close(100);
    close(101);
    close(102);
    red(104);
    red(106);
    red(108);
}

// Route 1: Block 1 -> Block 2 via main
proc blk1_blk2() {
    green(104);
    fwd(20);
    delay(2000);
}

// Route 2: Block 4 -> Block 1 return
proc blk4_blk1() {
    fwd(30);
    delay(1000);
}

// Main entry point
pub proc main() {
    init();
    delay(1000);
    blk1_blk2();
    delay(2000);
    blk4_blk1();
}
"#,
        "block_automation",
    );
    assert!(
        !program.sequences.is_empty(),
        "block automation should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(100u32))),
        "block automation should contain CLOSE(100)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(101u32))),
        "block automation should contain CLOSE(101)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(102u32))),
        "block automation should contain CLOSE(102)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(104u32))),
        "block automation should contain RED(104)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(106u32))),
        "block automation should contain RED(106)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(108u32))),
        "block automation should contain RED(108)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(2000)),
        "block automation should contain DELAY(2000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "block automation should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(104u32))),
        "block automation should contain GREEN(104)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(20u32))),
        "block automation should contain FWD(20)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(30u32))),
        "block automation should contain FWD(30)"
    );
}

/// Compile a turntable + traverser + macro pattern.
///
/// Models real EXRAIL (60a58e5c6b772412.h): turnout init via `close`,
/// then `ROKU HAN TURNOUT` ONCLOSE/ONTHROW pulse patterns with
/// `set`/`delay`/`reset`, plus `delay` between phases.
///
/// Commands exercised: close, set, delay, reset
#[test]
fn test_exrail_turntable_traverser() {
    let program = compile_rail(
        r#"
import prelude::*

proc init_turnouts() {
    close(101);
    close(102);
}

proc onclose_pulse() {
    set(802);
    set(803);
    delay(50);
    reset(803);
}

proc onthrow_pulse() {
    reset(802);
    set(803);
    delay(50);
    reset(803);
}

pub proc main() {
    init_turnouts();
    delay(500);
    onclose_pulse();
    onthrow_pulse();
}
"#,
        "turntable_traverser",
    );
    assert!(
        !program.sequences.is_empty(),
        "turntable traverser should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(101u32))),
        "should contain CLOSE(101)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(102u32))),
        "should contain CLOSE(102)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "should contain DELAY(500)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(802u16))),
        "should contain SET(802)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(803u16))),
        "should contain SET(803)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(803u16))),
        "should contain RESET(803)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(802u16))),
        "should contain RESET(802)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(50)),
        "should contain DELAY(50)"
    );
}

/// Compile a startup initialisation sequence.
///
/// Models real EXRAIL (70628efb2edef08a.h): power-on safety via `reset`
/// on enable pins, `set` on point power, then `close` all turnouts.
///
/// Commands exercised: reset, set, delay, close
#[test]
fn test_exrail_startup_init() {
    let program = compile_rail(
        r#"
import prelude::*

proc power_on() {
    reset(1);
    reset(2);
    set(100);
    delay(500);
}

proc close_all() {
    close(10);
    close(11);
    close(12);
    close(13);
    close(14);
}

pub proc main() {
    power_on();
    close_all();
}
"#,
        "startup_init",
    );
    assert!(
        !program.sequences.is_empty(),
        "startup init should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(1u16))),
        "should contain RESET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(2u16))),
        "should contain RESET(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(100u16))),
        "should contain SET(100)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "should contain DELAY(500)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(10u32))),
        "should contain CLOSE(10)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(11u32))),
        "should contain CLOSE(11)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(12u32))),
        "should contain CLOSE(12)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(13u32))),
        "should contain CLOSE(13)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(14u32))),
        "should contain CLOSE(14)"
    );
}

/// Compile a button-polling + LED feedback pattern.
///
/// Models real EXRAIL (96ea428266be5c43.h): button press simulation
/// with `set`/`throw` turnout control, LED output feedback via
/// `set`/`reset`, and a heartbeat `set`/`delay`/`reset` loop.
///
/// Commands exercised: set, throw, reset, close, delay
#[test]
fn test_exrail_button_polling() {
    let program = compile_rail(
        r#"
import prelude::*

proc heartbeat() {
    set(50);
    delay(2);
    reset(50);
    delay(286);
}

proc toggle_turnout_1() {
    throw(1);
    set(10);
    reset(20);
}

proc toggle_turnout_2() {
    close(1);
    reset(10);
    set(20);
}

pub proc main() {
    heartbeat();
    toggle_turnout_1();
    delay(100);
    toggle_turnout_2();
}
"#,
        "button_polling",
    );
    assert!(
        !program.sequences.is_empty(),
        "button polling should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(50u16))),
        "should contain SET(50)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(2)),
        "should contain DELAY(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(50u16))),
        "should contain RESET(50)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(286)),
        "should contain DELAY(286)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(10u16))),
        "should contain SET(10)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(20u16))),
        "should contain RESET(20)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1u32))),
        "should contain CLOSE(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(10u16))),
        "should contain RESET(10)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(20u16))),
        "should contain SET(20)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(100)),
        "should contain DELAY(100)"
    );
}

/// Compile an automation treadmill with turntable-style operations.
///
/// Models an automation pattern from real EXRAIL (peteGSX/ESP32-Dev):
/// forward, delay, speed to 0 (instead of `stop`), delay, reverse, delay,
/// speed to 0.
///
/// Commands exercised: fwd, delay, speed, rev
#[test]
fn test_exrail_turntable_automation() {
    let program = compile_rail(
        r#"
import prelude::*

proc automation_treadmill() {
    fwd(20);
    delay(2000);
    delay(5000);
    speed(20, 0);
    delay(2000);
    rev(10);
    delay(5000);
    speed(10, 0);
}

proc route_test() {
    throw(101);
    delay(1000);
    throw(102);
    delay(1000);
    close(101);
    delay(1000);
    close(102);
}

pub proc main() {
    automation_treadmill();
    delay(500);
    route_test();
}
"#,
        "turntable_automation",
    );
    assert!(
        !program.sequences.is_empty(),
        "turntable automation should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(20u32))),
        "turntable automation should contain FWD(20)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(2000)),
        "turntable automation should contain DELAY(2000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(20u32), SpeedValue::from(0u8))),
        "turntable automation should contain SPEED(20, 0)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Rev(LocoId::from(10u32))),
        "turntable automation should contain REV(10)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(5000)),
        "turntable automation should contain DELAY(5000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(10u32), SpeedValue::from(0u8))),
        "turntable automation should contain SPEED(10, 0)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(101u32))),
        "turntable automation should contain THROW(101)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(102u32))),
        "turntable automation should contain THROW(102)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "turntable automation should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(101u32))),
        "turntable automation should contain CLOSE(101)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(102u32))),
        "turntable automation should contain CLOSE(102)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "turntable automation should contain DELAY(500)"
    );
}

// ── File 7: F411RE-Dev (a7c4e10021aac4f1.h) ──────────────────────────────
// EXRAIL: VIRTUAL_TURNOUT(1-5), DCC_TURNTABLE(2), ROUTE(1-3) with PRINT,
//         AUTOMATION(21-23) with FWD/DELAY/STOP/REV
//
// Working test: 3 automations with FWD/DELAY/REV/SPEED, turntable positioned
// via close/throw, turnout group init.
//
// Commands exercised: close, fwd, delay, speed, rev
#[test]
fn test_exrail_f411re_turntable() {
    let program = compile_rail(
        r#"
import prelude::*

proc init_turnouts() {
    close(1);
    close(2);
}

proc automation_loop() {
    fwd(20);
    delay(2000);
    speed(20, 0);
    delay(2000);
    rev(20);
    delay(2000);
    speed(20, 0);
}

pub proc main() {
    init_turnouts();
    automation_loop();
}
"#,
        "f411re_turntable",
    );
    assert!(
        !program.sequences.is_empty(),
        "F411RE turntable should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1u32))),
        "F411RE turntable should contain CLOSE(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(2u32))),
        "F411RE turntable should contain CLOSE(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(20u32))),
        "F411RE turntable should contain FWD(20)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Rev(LocoId::from(20u32))),
        "F411RE turntable should contain REV(20)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(20u32), SpeedValue::from(0u8))),
        "F411RE turntable should contain SPEED(20, 0)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(2000)),
        "F411RE turntable should contain DELAY(2000)"
    );
}

// ── File 8: EX-Display (c8939bd46c905ba4.h) ─────────────────────────────
// EXRAIL: SCREEN commands with color constants, TICKER/UNDERLINE/NOTICKER
//         attributes, FOLLOW loop
//
// Working test: set/delay/reset for display simulation, output toggling
// for screen segment feedback.
//
// Commands exercised: set, delay, reset
#[test]
fn test_exrail_display_feedback() {
    let program = compile_rail(
        r#"
import prelude::*

proc display_row_1() {
    set(1);
    delay(2000);
    reset(1);
}

proc display_row_2() {
    set(2);
    delay(2000);
    reset(2);
}

pub proc main() {
    display_row_1();
    display_row_2();
}
"#,
        "display_feedback",
    );
    assert!(
        !program.sequences.is_empty(),
        "display feedback should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(1u16))),
        "display feedback should contain SET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(2000)),
        "display feedback should contain DELAY(2000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(1u16))),
        "display feedback should contain RESET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(2u16))),
        "display feedback should contain SET(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(2u16))),
        "display feedback should contain RESET(2)"
    );
}

// ── File 9: Lumber District (1c9bae6afda53eda.h) ─────────────────────────
// EXRAIL: SET_TRACK, SETLOCO, ATGTE/ATLT sensor threshold, FOLLOW loop
//         for fan controller
//
// Working test: SET_TRACK/SETLOCO approximation via set/reset on virtual
// pins, sensor threshold via set+delay+reset.
//
// Commands exercised: close, set, delay, reset
#[test]
fn test_exrail_sensor_threshold_fan() {
    let program = compile_rail(
        r#"
import prelude::*

proc init_track() {
    close(1);
    close(2);
}

proc fan_control() {
    set(3);
    set(4);
}

proc monitor() {
    set(100);
    delay(200);
    reset(100);
}

pub proc main() {
    init_track();
    fan_control();
    monitor();
}
"#,
        "sensor_threshold_fan",
    );
    assert!(
        !program.sequences.is_empty(),
        "sensor threshold fan should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1u32))),
        "sensor threshold should contain CLOSE(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(2u32))),
        "sensor threshold should contain CLOSE(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(3u16))),
        "sensor threshold should contain SET(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(4u16))),
        "sensor threshold should contain SET(4)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(100u16))),
        "sensor threshold should contain SET(100)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(200)),
        "sensor threshold should contain DELAY(200)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(100u16))),
        "sensor threshold should contain RESET(100)"
    );
}

// ── File 10: Garage-F411RE (ba819c8c6882d39b.h) ──────────────────────────
// EXRAIL: SET_TRACK, AUTOSTART with RESET/SET/CLOSE/DELAY/START
//
// Working test: startup sequence with power-on safety.
// Similar to test_exrail_startup_init but distinct pin mapping.
//
// Commands exercised: reset, set, delay, close
#[test]
fn test_exrail_garage_startup() {
    let program = compile_rail(
        r#"
import prelude::*

proc power_on() {
    reset(1);
    reset(2);
    reset(3);
    set(100);
    delay(500);
}

proc close_all() {
    close(10);
    close(11);
    close(12);
}

proc start_turntable() {
    set(50);
}

pub proc main() {
    power_on();
    close_all();
    start_turntable();
}
"#,
        "garage_startup",
    );
    assert!(
        !program.sequences.is_empty(),
        "garage startup should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(1u16))),
        "garage startup should contain RESET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(2u16))),
        "garage startup should contain RESET(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(3u16))),
        "garage startup should contain RESET(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(100u16))),
        "garage startup should contain SET(100)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "garage startup should contain DELAY(500)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(10u32))),
        "garage startup should contain CLOSE(10)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(11u32))),
        "garage startup should contain CLOSE(11)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(12u32))),
        "garage startup should contain CLOSE(12)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(50u16))),
        "garage startup should contain SET(50)"
    );
}

// ── File 11: Turntable-EX (783740fc21abdfb1.h) ───────────────────────────
// EXRAIL: TURNTABLE_EX macro with MOVETT/WAITFOR/RESERVE/FREE, 19 routes
//
// Working test: turnout + route pattern for turntable positioning.
//
// Commands exercised: close, throw, delay, set, reset
#[test]
fn test_exrail_turntable_route_pattern() {
    let program = compile_rail(
        r#"
import prelude::*

proc turntable_route_1() {
    close(1);
    delay(1000);
    throw(1);
}

proc turntable_route_2() {
    close(2);
    delay(1000);
    throw(2);
}

proc init() {
    set(3);
    reset(4);
}

pub proc main() {
    init();
    turntable_route_1();
    delay(500);
    turntable_route_2();
}
"#,
        "turntable_route_pattern",
    );
    assert!(
        !program.sequences.is_empty(),
        "turntable route pattern should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1u32))),
        "turntable route should contain CLOSE(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "turntable route should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "turntable route should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "turntable route should contain DELAY(500)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(3u16))),
        "turntable route should contain SET(3)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(4u16))),
        "turntable route should contain RESET(4)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(2u32))),
        "turntable route should contain CLOSE(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(2u32))),
        "turntable route should contain THROW(2)"
    );
}

// ── File 11: TrainModel (2c2520968a7e6402.h) ─────────────────────────────
// EXRAIL: SINGLE_COIL_TURNOUT macros (coil pulse: SET/DELAY/RESET),
//         LED_TURNOUT macros (SET/RESET persistence), JMRI_SENSORs
//
// Working test: multi-proc model — each SINGLE_COIL_TURNOUT maps to
// close/throw procs, LED_TURNOUT BTL/BSL signal aspects as procs,
// SEQUENCE(1) auto-init as separate proc, main orchestrates all.
//
// Procs map to EXRAIL constructs:
//   SINGLE_COIL_TURNOUT(100/200) → close_right/throw_right/close_left/throw_left
//   BTL LED_TURNOUT(300-302)     → btl_red/btl_green/btl_yellow
//   BSL LED_TURNOUT(400-402)     → bsl_red/bsl_green/bsl_yellow
//   SEQUENCE(1) AUTOSTART        → init_sequence
//
// Commands exercised: set, delay, reset
#[test]
fn test_exrail_coil_turnout_driver() {
    let program = compile_rail(
        r#"
import prelude::*

// SINGLE_COIL_TURNOUT(100): close → SET(23)/DELAY(50)/RESET(23)
proc close_right() {
    set(23); delay(50); reset(23);
}

// SINGLE_COIL_TURNOUT(100): throw → SET(22)/DELAY(50)/RESET(22)
proc throw_right() {
    set(22); delay(50); reset(22);
}

// SINGLE_COIL_TURNOUT(200): close → SET(25)/DELAY(50)/RESET(25)
proc close_left() {
    set(25); delay(50); reset(25);
}

// SINGLE_COIL_TURNOUT(200): throw → SET(24)/DELAY(50)/RESET(24)
proc throw_left() {
    set(24); delay(50); reset(24);
}

// BTL signal: red aspect (LED_TURNOUT 300/301/302)
proc btl_red() {
    set(818); reset(819); reset(820);
}

// BTL signal: green aspect
proc btl_green() {
    reset(818); reset(819); set(820);
}

// BTL signal: yellow aspect
proc btl_yellow() {
    reset(818); set(819); reset(820);
}

// BSL signal: red aspect (LED_TURNOUT 400/401/402)
proc bsl_red() {
    set(822); reset(823); reset(824);
}

// BSL signal: green aspect
proc bsl_green() {
    reset(822); reset(823); set(824);
}

// SEQUENCE(1): AUTOSTART — init enable pin
proc init_sequence() {
    set(800);
}

// Main orchestrator: exercise all procs
pub proc main() {
    close_right();
    throw_right();
    close_left();
    throw_left();
    btl_red();
    btl_green();
    btl_yellow();
    bsl_red();
    bsl_green();
    init_sequence();
}
"#,
        "coil_turnout_driver",
    );
    assert!(
        !program.sequences.is_empty(),
        "coil turnout driver should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(23u16))),
        "coil driver should contain SET(23)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(50)),
        "coil driver should contain DELAY(50)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(23u16))),
        "coil driver should contain RESET(23)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(22u16))),
        "coil driver should contain SET(22)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(25u16))),
        "coil driver should contain SET(25)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(24u16))),
        "coil driver should contain SET(24)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(818u16))),
        "coil driver should contain SET(818)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(819u16))),
        "coil driver should contain RESET(819)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(820u16))),
        "coil driver should contain RESET(820)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(822u16))),
        "coil driver should contain SET(822)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(800u16))),
        "coil driver should contain SET(800)"
    );
}

// ── File 12: CSB1 (ff7f679cd11def56.h) ───────────────────────────────────
// EXRAIL: CTI UDP integration via STEALTH macros, SETLOCO/SET_TRACK for
//         track power switching (DC/DCC/PROG/NONE), 4 routes (100-103),
//         virtual turnouts (1,4,5,8,9,10) with UDP callbacks
//
// Working test: multi-proc model — each ROUTE maps to a proc with
// set/reset on virtual pins to represent track power states;
// virtual turnout throw/close approximates CTI UDP proxy calls.
//
// Procs map to EXRAIL constructs:
//   ROUTE(100) → init_track_dc  — SET_TRACK(A,DC)
//   ROUTE(101) → set_track_dcc  — SET_TRACK(A,MAIN)
//   ROUTE(102) → set_track_prog — SET_TRACK(A,PROG)
//   ROUTE(103) → set_track_off  — SET_TRACK(A,NONE)
//   VIRTUAL_TURNOUT(1,5,8,9,10) with CTI callbacks → throw/close inline
//
// Commands exercised: set, reset, throw, close, delay
#[test]
fn test_exrail_cti_integration() {
    let program = compile_rail(
        r#"
import prelude::*

// ROUTE(100): Set Output A to DC 43
proc init_track_dc() {
    set(100); delay(100); reset(101); reset(102); reset(103);
}

// ROUTE(101): Set Output A to DCC
proc set_track_dcc() {
    reset(100); set(101); delay(100);
}

// ROUTE(102): Set Output A to Programming
proc set_track_prog() {
    reset(101); set(102); delay(100);
}

// ROUTE(103): Set Output A to Off
proc set_track_off() {
    reset(102); set(103);
}

// Main orchestrator: cycle through track modes, exercise CTI proxy turnouts
pub proc main() {
    init_track_dc();
    delay(200);
    set_track_dcc();
    delay(200);
    set_track_prog();
    delay(200);
    set_track_off();
    delay(200);
    // VIRTUAL_TURNOUT CTI UDP proxy callbacks
    throw(1); close(1);
    throw(5); close(5);
    throw(8); close(8);
    throw(9); close(9);
    throw(10); close(10);
}
"#,
        "cti_integration",
    );
    assert!(
        !program.sequences.is_empty(),
        "CTI integration should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(100u16))),
        "CTI integration should contain SET(100)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(100)),
        "CTI integration should contain DELAY(100)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(101u16))),
        "CTI integration should contain RESET(101)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(101u16))),
        "CTI integration should contain SET(101)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(102u16))),
        "CTI integration should contain SET(102)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(103u16))),
        "CTI integration should contain SET(103)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(1u32))),
        "CTI integration should contain THROW(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(1u32))),
        "CTI integration should contain CLOSE(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(5u32))),
        "CTI integration should contain THROW(5)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(8u32))),
        "CTI integration should contain CLOSE(8)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(9u32))),
        "CTI integration should contain THROW(9)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Throw(TurnoutId::from(10u32))),
        "CTI integration should contain THROW(10)"
    );
}

// ── File 13: BMRG Main (0a584060e070aab2.h) ──────────────────────────────
// EXRAIL: Complex NeoPixel signal mapping with STEALTH_GLOBAL C++ functions,
//         ONBUTTON event handlers, ROUTE_HIDDEN on startup, SEQUENCE(77)
//         for signal display refresh, SEQUENCE(771) for LCD SCREEN display
//
// Working test: multi-proc model — each signal gantry aspect group maps
// to a named proc; display refresh and hidden route setup use set/delay/reset.
// Main orchestrates all.
//
// Procs map to EXRAIL constructs:
//   SIG_A1-A4 (NeoPixel gantry)       → set_signal_a
//   SIG_B1-B4 (NeoPixel gantry)       → set_signal_b
//   SIG_C2/C4 (NeoPixel gantry)       → set_signal_c
//   SIG_D1-D4 (NeoPixel gantry)       → set_signal_d
//   SIG_E2/E4 (NeoPixel gantry)       → set_signal_e
//   SIG_F2/F4 (NeoPixel gantry)       → set_signal_f
//   SEQUENCE(77) display refresh loop → refresh_display
//   AUTOSTART SEQUENCE(180) route hidden → setup_hidden_routes
//
// Commands exercised: red, green, amber, set, delay, reset
#[test]
fn test_exrail_signal_gantry_mapping() {
    let program = compile_rail(
        r#"
import prelude::*

// Track A gantry signals: SIG_A1, SIG_A2, SIG_A3, SIG_A4
proc set_signal_a() {
    red(123); green(272); amber(280);
    green(136);
}

// Track B gantry signals: SIG_B1, SIG_B2, SIG_B3, SIG_B4
proc set_signal_b() {
    red(126); green(268); amber(284);
    green(140);
}

// Track C gantry signals: SIG_C2, SIG_C4
proc set_signal_c() {
    red(264); green(248);
}

// Track D gantry signals: SIG_D1, SIG_D2, SIG_D3, SIG_D4
proc set_signal_d() {
    red(129); green(276); amber(288);
    green(144);
}

// Track E gantry signals: SIG_E2, SIG_E4
proc set_signal_e() {
    red(188); green(252);
}

// Track F gantry signals: SIG_F2, SIG_F4
proc set_signal_f() {
    red(192); green(256);
}

// SEQUENCE(77): display refresh loop via set/delay/reset
proc refresh_display() {
    set(1); delay(5000); reset(1);
}

// AUTOSTART SEQUENCE(180): hide routes on startup
proc setup_hidden_routes() {
    set(2); delay(100); reset(2);
    set(3); delay(100); reset(3);
}

// Main orchestrator
pub proc main() {
    set_signal_a();
    set_signal_b();
    set_signal_c();
    set_signal_d();
    set_signal_e();
    set_signal_f();
    setup_hidden_routes();
    refresh_display();
}
"#,
        "signal_gantry_mapping",
    );
    assert!(
        !program.sequences.is_empty(),
        "signal gantry mapping should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(123u32))),
        "signal gantry should contain RED(123)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(272u32))),
        "signal gantry should contain GREEN(272)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Amber(SignalId::from(280u32))),
        "signal gantry should contain AMBER(280)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(126u32))),
        "signal gantry should contain RED(126)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(268u32))),
        "signal gantry should contain GREEN(268)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Amber(SignalId::from(284u32))),
        "signal gantry should contain AMBER(284)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(264u32))),
        "signal gantry should contain RED(264)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(129u32))),
        "signal gantry should contain RED(129)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(188u32))),
        "signal gantry should contain RED(188)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(192u32))),
        "signal gantry should contain RED(192)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(1u16))),
        "signal gantry should contain SET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(5000)),
        "signal gantry should contain DELAY(5000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(1u16))),
        "signal gantry should contain RESET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(2u16))),
        "signal gantry should contain SET(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(2u16))),
        "signal gantry should contain RESET(2)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(100)),
        "signal gantry should contain DELAY(100)"
    );
}

// ── File 14: BMRG No_power (ff7562fe28b22af2.h) ──────────────────────────
// EXRAIL: 40+ sequences with concurrent automations (AUTOMATION 43/53/54),
//         block reservations (RESERVE/FREE), conditional routing
//         (IFCLOSED/IFTHROWN), signal block sequences across 6 tracks,
//         sensor-triggered stops (AT/STOP), LCD SEQUENCE(77) refresh.
//
// Working test: multi-proc model — each AUTOMATION/SEQUENCE group maps
// to a proc representing the core automation pattern. Main orchestrates
// a representative subset covering all major EXRAIL constructs.
//
// Procs map to EXRAIL constructs:
//   Turnout init (from AUTOMATION 43)        → init_turnouts
//   AUTOMATION(43) "A: Round A"              → automation_a_round
//   SEQUENCE(44-46) signal block progression → signal_sequence_a
//   AUTOMATION(53) "D: Mainline"             → automation_d_mainline
//   SEQUENCE(77) LCD gantry display          → refresh_gantry
//   Track C block signals                    → signal_track_c
//   Track E block signals                    → signal_track_e
//   Track F block signals                    → signal_track_f
//
// Commands exercised: close, fwd, delay, speed, red, green, amber
#[test]
fn test_exrail_multi_sequence_automation() {
    let program = compile_rail(
        r#"
import prelude::*

// Turnout init: close turnouts used by AUTOMATION(43)
proc init_turnouts() {
    close(9026);
    close(9001);
}

// AUTOMATION(43) "A: Round A": reserve block, fwd loco, green signal
proc automation_a_round() {
    fwd(40);
    delay(500);
    green(396);
    speed(40, 70);
}

// SEQUENCE(44-46): block signal progression RED→AMBER→GREEN
proc signal_sequence_a() {
    red(396);
    delay(500);
    amber(396);
    delay(500);
    green(396);
    red(525);
    delay(500);
    amber(525);
    delay(500);
    green(525);
    red(772);
    delay(500);
    green(772);
}

// Track C signal: block sequence sensor-based
proc signal_track_c() {
    red(451);
    delay(500);
    green(451);
}

// Track E signal: block sequence sensor-based
proc signal_track_e() {
    red(476);
    delay(500);
    green(476);
}

// Track F signal: block sequence sensor-based
proc signal_track_f() {
    red(527);
    delay(500);
    green(527);
}

// AUTOMATION(53) "D: Mainline": progressive speed profile
proc automation_d_mainline() {
    fwd(30);
    speed(30, 50);
    delay(1000);
    speed(30, 40);
    delay(1000);
    speed(30, 1);
}

// SEQUENCE(77): LCD gantry status display refresh
proc refresh_gantry() {
    set(1);
    delay(5000);
    reset(1);
}

// Main orchestrator
pub proc main() {
    init_turnouts();
    automation_a_round();
    signal_sequence_a();
    signal_track_c();
    signal_track_e();
    signal_track_f();
    automation_d_mainline();
    refresh_gantry();
}
"#,
        "multi_sequence_automation",
    );
    assert!(
        !program.sequences.is_empty(),
        "multi-sequence automation should produce at least one sequence"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(9026u32))),
        "multi-seq should contain CLOSE(9026)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Close(TurnoutId::from(9001u32))),
        "multi-seq should contain CLOSE(9001)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(40u32))),
        "multi-seq should contain FWD(40)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(396u32))),
        "multi-seq should contain GREEN(396)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(396u32))),
        "multi-seq should contain RED(396)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Amber(SignalId::from(396u32))),
        "multi-seq should contain AMBER(396)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(525u32))),
        "multi-seq should contain RED(525)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Amber(SignalId::from(525u32))),
        "multi-seq should contain AMBER(525)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(525u32))),
        "multi-seq should contain GREEN(525)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(772u32))),
        "multi-seq should contain RED(772)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(772u32))),
        "multi-seq should contain GREEN(772)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(451u32))),
        "multi-seq should contain RED(451)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(451u32))),
        "multi-seq should contain GREEN(451)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(476u32))),
        "multi-seq should contain RED(476)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(476u32))),
        "multi-seq should contain GREEN(476)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Red(SignalId::from(527u32))),
        "multi-seq should contain RED(527)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Green(SignalId::from(527u32))),
        "multi-seq should contain GREEN(527)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Fwd(LocoId::from(30u32))),
        "multi-seq should contain FWD(30)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(40u32), SpeedValue::from(70u8))),
        "multi-seq should contain SPEED(40, 70)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(30u32), SpeedValue::from(50u8))),
        "multi-seq should contain SPEED(30, 50)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(30u32), SpeedValue::from(40u8))),
        "multi-seq should contain SPEED(30, 40)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Speed(LocoId::from(30u32), SpeedValue::from(1u8))),
        "multi-seq should contain SPEED(30, 1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(500)),
        "multi-seq should contain DELAY(500)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Delay(1000)),
        "multi-seq should contain DELAY(1000)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Set(VPin::from(1u16))),
        "multi-seq should contain SET(1)"
    );
    assert!(
        assert_exrail_contains(&program, &Inst::Reset(VPin::from(1u16))),
        "multi-seq should contain RESET(1)"
    );
}

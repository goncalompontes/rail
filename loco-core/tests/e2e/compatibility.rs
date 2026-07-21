//! Compatibility tests — validate the *intended* composite syntax.
//!
//! These tests are feature-gated on `e2e-compat` because they target
//! syntax that requires stdlib types (e.g. `Turnout`, `Loco`) which do
//! not yet exist. They will fail to compile; the test captures the
//! compilation error for the error catalog rather than panicking.
//!
//! This module is only compiled when the `e2e-compat` feature is
//! enabled: `cargo test --features e2e-compat -p rail-core`

use bumpalo::Bump;
use loco_core::semantic::session::Session;

/// Run a single compatibility test: write source to a temp dir, attempt
/// compilation, print a structured result line, and never panic.
///
/// Prints one of:
///   COMPAT OK   (test_name): COMPILED OK (N sequences)
///   COMPAT ERROR (test_name): ErrorKind — message
fn run_compat_test(source: &str, test_name: &str) {
    let tmp = std::env::temp_dir().join(format!("rail-e2e-{test_name}"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("failed to create temp directory");

    std::fs::write(tmp.join("main.rail"), source).expect("failed to write main.rail");

    let arena = Bump::new();
    let mut session = Session::new();
    let result = session.compile(&tmp, &arena);
    let _ = std::fs::remove_dir_all(&tmp);

    match result {
        Ok(output) => {
            eprintln!(
                "COMPAT OK ({}): COMPILED OK ({} sequences)",
                test_name,
                output.exrail.sequences.len()
            );
        }
        Err(e) => {
            // Determine the error category from the variant name.
            let category = match &e {
                loco_core::semantic::session::CompileError::Resolution(_) => "ResolutionError",
                loco_core::semantic::session::CompileError::TypeCheck(_) => "TypeError",
                loco_core::semantic::session::CompileError::Lower(_) => "LowerError",
            };
            eprintln!("COMPAT ERROR ({test_name}): {category}");
            for line in format!("{e}").lines() {
                eprintln!("  | {line}");
            }
        }
    }
}

// ── Test scenarios ───────────────────────────────────────────

/// Test 1: Turnout composite with method-call syntax.
///   `new Turnout { pin: 1 }`, `t.throw()`, `t.close()`
#[test]
fn test_compat_turnout() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let t = new Turnout { pin: 1 }

pub proc main() {
    t.throw();
    t.close();
}
"#,
        "compat-turnout",
    );
}

/// Test 2: Sensor composite with `wait` intrinsic.
///   `new Sensor { pin: 4 }`, `wait(s)`
#[test]
fn test_compat_sensor() {
    run_compat_test(
        r#"
import prelude::*
import sensor::*

let s = new Sensor { pin: 4 }

pub proc main() {
    wait(s);
}
"#,
        "compat-sensor",
    );
}

/// Test 3: Loco composite with loco-specific methods.
///   `new Loco { id: 3 }`, `.forward(80)`, `.reverse(80)`, `.stop()`,
///   `.speed(50)`, `.function_on(1)`, `.function_off(2)`
#[test]
fn test_compat_loco() {
    run_compat_test(
        r#"
import prelude::*
import loco::*

let loco = new Loco { id: 3 }

pub proc main() {
    loco.forward(80);
    loco.reverse(80);
    loco.stop();
    loco.speed(50);
    loco.function_on(1);
    loco.function_off(2);
}
"#,
        "compat-loco",
    );
}

/// Test 4: Full shuttle using composites.
///   Mix of `Turnout` and `Loco` with methods and prelude intrinsics.
#[test]
fn test_compat_shuttle_full() {
    run_compat_test(
        r#"
import prelude::*
import loco::*
import turnout::*

let t = new Turnout { pin: 1 }
let loco = new Loco { id: 3 }

pub proc main() {
    t.throw();
    delay(1000);
    loco.forward(80);
    wait(t);
    loco.stop();
    t.close();
}
"#,
        "compat-shuttle-full",
    );
}

/// Test 5: Signal composite with color methods.
///   `new Signal { pin: 5 }`, `.red()`, `.green()`, `.amber()`
#[test]
fn test_compat_signal() {
    run_compat_test(
        r#"
import prelude::*
import signal::*

let sig = new Signal { pin: 5 }

pub proc main() {
    sig.red();
    sig.green();
    sig.amber();
}
"#,
        "compat-signal",
    );
}

/// Test 6: Composite destructor — `close` on a `Turnout`.
///   Ensures that `new Turnout { pin: 1 }` + `turnout.close()` goes through
///   the method-call path.
#[test]
fn test_compat_turnout_destructor() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let turnout = new Turnout { pin: 1 }

pub proc main() {
    turnout.close();
}
"#,
        "compat-turnout-close",
    );
}

/// Test 7: Wait on turnout trigger.
///   `wait(t)` where `t` is a `Turnout`.
#[test]
fn test_compat_wait_turnout() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let t = new Turnout { pin: 1 }

pub proc main() {
    throw(1);
    delay(500);
    wait(t);
    close(1);
}
"#,
        "compat-wait-turnout",
    );
}

/// Test 8: Named field init syntax.
///   `new Turnout { id: 1, name: "main" }`
///
/// NOTE: `new Turnout { ... }` uses named-field syntax, which requires a
/// `composite` definition of `Turnout` with matching fields.
#[test]
fn test_compat_named_init() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let t = new Turnout { id: 1, name: "main" }

pub proc main() {
    t.throw();
}
"#,
        "compat-named-init",
    );
}

/// Test 9: Sensor conditional — `if s then ...`.
///   `Sensor` as a boolean-like value.
#[test]
fn test_compat_sensor_conditional() {
    run_compat_test(
        r#"
import prelude::*
import sensor::*

let s = new Sensor { pin: 4 }

pub proc main() {
    if s {
        throw(1);
    } else {
        close(1);
    }
}
"#,
        "compat-sensor-cond",
    );
}

/// Test 10: Loco speed with function — `.speed(50)`, `.function_on(1)`.
#[test]
fn test_compat_loco_speed_function() {
    run_compat_test(
        r#"
import prelude::*
import loco::*

let loco = new Loco { id: 3 }

pub proc main() {
    loco.speed(50);
    loco.function_on(1);
    delay(2000);
    loco.function_off(1);
}
"#,
        "compat-loco-fn",
    );
}

/// Test 11: Composite field access — `t.id`.
#[test]
fn test_compat_field_access() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let t = new Turnout { pin: 1 }

pub proc main() {
    let id = t.id;
    throw(id);
}
"#,
        "compat-field-access",
    );
}

/// Test 12: Signal approach — mixture of `Turnout` and `Signal`
/// composites in the same procedure, with method-call syntax.
#[test]
fn test_compat_signal_approach() {
    run_compat_test(
        r#"
import prelude::*
import signal::*
import turnout::*

let sig = new Signal { pin: 1 }
let t = new Turnout { pin: 2 }

pub proc main() {
    t.throw();
    sig.green();
    delay(1000);
    t.close();
    sig.red();
}
"#,
        "compat-signal-approach",
    );
}

/// Test 13: Emergency stop with Sensor composite, wait, print, and poweroff.
///   `new Sensor { pin: 39 }`, `wait(emo)`, `print(...)`, `poweroff()`
#[test]
fn test_compat_emergency_stop() {
    run_compat_test(
        r#"
import prelude::*
import sensor::*

let emo = new Sensor { pin: 39 }

proc emergency_stop() {
    wait(emo);
    print("EMO STOP");
    poweroff();
}

pub proc main() {
    emergency_stop();
}
"#,
        "compat-emergency-stop",
    );
}

/// Test 14: Block automation with Turnout and Signal composites,
///   method-call syntax, and conditional `if` expression.
#[test]
fn test_compat_block_automation() {
    run_compat_test(
        r#"
import prelude::*
import loco::*
import signal::*
import turnout::*

let trn1 = new Turnout { pin: 100 }
let trn2 = new Turnout { pin: 101 }
let trn3 = new Turnout { pin: 102 }
let sig1 = new Signal { pin: 104 }
let sig2 = new Signal { pin: 106 }
let sig3 = new Signal { pin: 108 }
let loco = new Loco { id: 20 }

proc blk1_exit() {
    if choose_blk2 {
        follow(blk1_blk2);
    } else {
        follow(blk1_blk3);
    }
}

proc blk1_blk2() {
    if trn1.thrown() {
        sig1.amber();
        delay(2000);
        sig1.red();
        trn1.close();
        delay(2000);
    }
    sig1.green();
    loco.forward(20);
    after(sns2);
    follow(blk2_blk4);
}

proc blk1_blk3() {
    if trn1.closed() {
        sig1.amber();
        delay(2000);
        sig1.red();
        trn1.throw();
        delay(2000);
    }
    sig1.green();
    loco.forward(10);
    at(sns3);
    loco.stop();
    delay_random(10000, 15000);
    loco.forward(10);
    at(sns5);
    follow(blk3_blk4);
}

proc blk2_blk4() {
    if trn2.thrown() {
        sig2.amber();
        sig3.amber();
        delay(2000);
        sig2.red();
        sig3.red();
        trn2.close();
        delay(2000);
    }
    sig2.green();
    loco.forward(20);
    after(sns4);
    follow(blk4_blk1);
}

proc blk3_blk4() {
    if trn2.closed() {
        sig2.amber();
        sig3.amber();
        delay(2000);
        sig2.red();
        sig3.red();
        trn2.throw();
        delay(2000);
    }
    sig3.green();
    loco.forward(20);
    after(sns5);
    follow(blk4_blk1);
}

proc blk4_blk1() {
    loco.forward(30);
    after(sns1);
    follow(blk1_exit);
}

pub proc main() {
    trn1.close();
    trn2.close();
    trn3.close();
    sig1.red();
    sig2.red();
    sig3.red();
    follow(blk1_exit);
}
"#,
        "compat-block-automation",
    );
}

/// Test 16: Turntable + Traverser with macro-style composites.
///   `new Turntable(600)`, `.move_to(1)`, `wait(tt)`, `.home()`
///   `new Turnout { pin: 101 }`, `.close()`, `.throw()`
#[test]
fn test_compat_turntable_traverser() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let trn1 = new Turnout { pin: 101 }
let tt = new Turntable(600)

proc init_turnouts() {
    trn1.close();
}

proc move_to_position_1() {
    tt.move_to(1);
    wait(tt);
}

proc home() {
    tt.home();
    wait(tt);
}

pub proc main() {
    init_turnouts();
    move_to_position_1();
    home();
}
"#,
        "compat-turntable-traverser",
    );
}

/// Test 17: Startup initialisation with composite turnouts.
///   `new Turnout { pin: 10 }`, `.close()`, `power_on()`, `start_turntable(1)`
#[test]
fn test_compat_startup_init() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let siding1 = new Turnout { pin: 10 }
let siding2 = new Turnout { pin: 11 }
let turntable = new Turntable(600)

proc power_on() {
    power_on();
    delay(500);
}

proc close_all() {
    siding1.close();
    siding2.close();
}

pub proc main() {
    power_on();
    close_all();
    turntable.move_to(1);
}
"#,
        "compat-startup-init",
    );
}

/// Test 18: Button polling + LED feedback with Output composites.
///   `new Output(10)`, `.on()`, `.off()`
///   `if button(1) { ... }`, `t1.is_thrown()`
#[test]
fn test_compat_button_polling() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let t1 = new Turnout { pin: 1 }
let led_thrown = new Output(10)
let led_closed = new Output(20)
let hb = new Output(50)

proc heartbeat() {
    hb.on();
    delay(2);
    hb.off();
    delay(286);
}

proc process_button(btn: Int) {
    if btn {
        if t1.is_thrown() {
            t1.close();
        } else {
            t1.throw();
        }
    }
}

proc update_leds() {
    if t1.is_thrown() {
        led_thrown.on();
        led_closed.off();
    } else {
        led_thrown.off();
        led_closed.on();
    }
}

pub proc main() {
    process_button(1);
    update_leds();
    heartbeat();
}
"#,
        "compat-button-polling",
    );
}

/// Test 15: Turntable automation with Loco composite, forward/reverse,
///   stop, and function control.
#[test]
fn test_compat_turntable_automation() {
    run_compat_test(
        r#"
import prelude::*
import loco::*
import turnout::*

let loco = new Loco { id: 20 }
let t1 = new Turnout { pin: 101 }
let t2 = new Turnout { pin: 102 }
let tt = new Turntable(2)

proc automation_treadmill() {
    loco.forward(80);
    delay(2000);
    loco.function_on(0);
    delay(5000);
    loco.stop();
    delay(2000);
    loco.reverse(60);
    delay(5000);
    loco.function_off(0);
    delay(2000);
    loco.stop();
}

proc route_test() {
    t1.throw();
    delay(1000);
    t2.throw();
    delay(1000);
    t1.close();
    delay(1000);
    t2.close();
}

pub proc main() {
    tt.add_position(1);
    route_test();
    automation_treadmill();
}
"#,
        "compat-turntable-automation",
    );
}

// ── File 7: F411RE-Dev (a7c4e10021aac4f1.h) ──────────────────────────────
// Compat: Turntable composite with add_position, multiple Turnout composites
//         for virtual turnouts, Loco with forward/stop/reverse.
#[test]
fn test_compat_f411re_turntable() {
    run_compat_test(
        r#"
import prelude::*
import loco::*
import turnout::*

let t1 = new Turnout { pin: 1 }
let loco = new Loco { id: 20 }
let tt = new Turntable(2)

proc init_turnouts() {
    t1.close();
}

proc automation_1() {
    loco.forward(80);
    delay(2000);
    loco.stop();
    delay(2000);
    loco.reverse(80);
    delay(2000);
    loco.stop();
}

pub proc main() {
    init_turnouts();
    tt.add_position(1);
    automation_1();
}
"#,
        "compat-f411re-turntable",
    );
}

// ── File 8: EX-Display (c8939bd46c905ba4.h) ─────────────────────────────
// Compat: Display composite with screen/ticker/underline/noticker/clear
//         methods and string literals.
#[test]
fn test_compat_display_screen() {
    run_compat_test(
        r#"
import prelude::*
let d = new Display(1)

proc show_initial() {
    d.screen(1, 1, "Hello");
}

proc show_colors() {
    d.screen(1, 2, "Red text");
    d.ticker("Ticker text");
}

proc clear_display() {
    d.clear();
}

pub proc main() {
    show_initial();
    delay(2000);
    show_colors();
    delay(2000);
    clear_display();
}
"#,
        "compat-display-screen",
    );
}

// ── File 9: Lumber District (1c9bae6afda53eda.h) ─────────────────────────
// Compat: Track composite with set_track/set_loco intrinsics, Sensor with
//         at_least/at_most threshold intrisics, FOLLOW loop.
#[test]
fn test_compat_lumber_district() {
    run_compat_test(
        r#"
import prelude::*
import sensor::*

let track_a = new Track("A")
let fan = new Sensor { pin: 100 }

proc init() {
    track_a.set_main();
}

proc fan_on_high_temp() {
    at_least(fan, 500);
    fan.on();
}

proc fan_off_low_temp() {
    at_most(fan, 1000);
    fan.off();
}

pub proc main() {
    init();
    fan_on_high_temp();
    delay(1000);
    fan_off_low_temp();
}
"#,
        "compat-lumber-district",
    );
}

// ── File 10: Garage-F411RE (ba819c8c6882d39b.h) ──────────────────────────
// Compat: Turnout composites + power_on + start_turntable intrinsics
//         in a startup sequence pattern.
#[test]
fn test_compat_garage_startup() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let siding1 = new Turnout { pin: 10 }
let siding2 = new Turnout { pin: 11 }
let turntable = new Turntable(600)

proc power_on() {
    track_a.set_main();
    track_b.set_prog();
    power_on();
    delay(500);
}

proc close_all() {
    siding1.close();
    siding2.close();
}

pub proc main() {
    power_on();
    close_all();
    turntable.move_to(1);
}
"#,
        "compat-garage-startup",
    );
}

// ── File 11: Turntable-EX (783740fc21abdfb1.h) ───────────────────────────
// Compat: Turntable composite with move_to/wait_for/reserve/free/home
//         methods, simulating 19-position turntable routing.
#[test]
fn test_compat_turntable_ex() {
    run_compat_test(
        r#"
import prelude::*
let tt = new Turntable(600)

proc move_to_position_1() {
    tt.move_to(1);
    wait(tt);
}

proc move_to_position_2() {
    tt.move_to(2);
    wait(tt);
}

proc home() {
    tt.home();
    wait(tt);
}

proc calibrate() {
    tt.calibrate();
    wait(tt);
}

pub proc main() {
    home();
    move_to_position_1();
    move_to_position_2();
    calibrate();
}
"#,
        "compat-turntable-ex",
    );
}

// ── File 11: TrainModel (2c2520968a7e6402.h) ─────────────────────────────
// Compat: Turnout composite with pulse method, Signal composite for
//         BTL/BSL LED signal aspects (red/green/yellow), LED composite
//         for on/off, Sensor composite for current detection.
#[test]
fn test_compat_trainmodel_coil() {
    run_compat_test(
        r#"
import prelude::*
import sensor::*
import signal::*
import turnout::*

let right = new Turnout { pin: 100 }
let left = new Turnout { pin: 200 }
let led_test = new Turnout { pin: 150 }
let btl_red = new Signal { pin: 300 }
let btl_green = new Signal { pin: 302 }
let bsl_red = new Signal { pin: 400 }
let bsl_green = new Signal { pin: 402 }
let sensor1 = new Sensor { pin: 144 }

pub proc main() {
    right.coil_pulse(50);
    left.coil_pulse(50);
    led_test.close();
    led_test.throw();
    btl_red.red();
    btl_green.green();
    bsl_red.red();
    bsl_green.green();
    wait(sensor1);
}
"#,
        "compat-trainmodel-coil",
    );
}

// ── File 12: CSB1 (ff7f679cd11def56.h) ───────────────────────────────────
// Compat: Route composites with caption/active/inactive/caption methods,
//         set_loco/set_track intrinsics for track power switching,
//         Turnout composite with throw/close for CTI UDP proxy.
#[test]
fn test_compat_csb1_external() {
    run_compat_test(
        r#"
import prelude::*
import turnout::*

let dc_route = new Route(100)
let dcc_route = new Route(101)
let prog_route = new Route(102)
let off_route = new Route(103)
let turnout1 = new Turnout { pin: 1 }
let turnout5 = new Turnout { pin: 5 }
let turnout8 = new Turnout { pin: 8 }
let turnout9 = new Turnout { pin: 9 }

pub proc main() {
    set_loco(43);
    set_track("A", "DC");
    dc_route.caption("Active");
    dc_route.active();
    dcc_route.inactive();
    prog_route.inactive();
    off_route.inactive();
    turnout1.close();
    turnout5.throw();
    turnout8.close();
    turnout9.throw();
    set_track("B", "NONE");
}
"#,
        "compat-csb1-external",
    );
}

// ── File 13: BMRG Main (0a584060e070aab2.h) ──────────────────────────────
// Compat: Signal composites for NeoPixel gantry, button intrinsic for
//         ONBUTTON event handlers, stealth intrinsic for C++ STEALTH
//         integration, Display composite for LCD SCREEN.
#[test]
fn test_compat_bmrg_signal_gantry() {
    run_compat_test(
        r#"
import prelude::*
import signal::*

let sig_a1 = new Signal { pin: 123 }
let sig_a2 = new Signal { pin: 272 }
let sig_a3 = new Signal { pin: 280 }
let sig_a4 = new Signal { pin: 136 }
let sig_b1 = new Signal { pin: 126 }
let sig_c2 = new Signal { pin: 264 }
let sig_c4 = new Signal { pin: 248 }
let sig_d1 = new Signal { pin: 129 }
let sig_e2 = new Signal { pin: 188 }
let sig_f2 = new Signal { pin: 192 }
let sig_h1 = new Signal { pin: 429 }

pub proc main() {
    if button(1) {
        sig_a1.red();
        sig_a2.green();
        sig_a3.amber();
        sig_a4.green();
    }
    if button(2) {
        sig_b1.green();
        sig_c2.red();
        sig_c4.green();
        sig_d1.red();
    }
    if button(3) {
        sig_e2.green();
        sig_f2.amber();
        sig_h1.red();
    }
    stealth("ragSignal(SIG_A1, 741)");
    refresh_display();
}
"#,
        "compat-bmrg-signal-gantry",
    );
}

// ── File 14: BMRG No_power (ff7562fe28b22af2.h) ──────────────────────────
// Compat: Automation composite with reserve/free block methods, Block
//         composite for section reservation, at intrinsic for sensor
//         triggers, follow loops, concurrent signal block sequences,
//         multi-train concurrent patterns with Loco composites.
#[test]
fn test_compat_bmrg_no_power() {
    run_compat_test(
        r#"
import prelude::*
import loco::*
import signal::*

let block_a1 = new Block("A_B1")
let block_a2 = new Block("A_B2")
let block_a3 = new Block("A_B3")
let block_a4 = new Block("A_B4")
let block_d1 = new Block("D_B1")
let loco_a = new Loco { id: 40 }
let loco_d = new Loco { id: 30 }
let sig_a1 = new Signal { pin: 396 }
let sig_a2 = new Signal { pin: 525 }
let sig_a3 = new Signal { pin: 772 }
let sig_d1 = new Signal { pin: 451 }

pub proc main() {
    // Automation A: Round A — block reservation chain
    block_a1.reserve();
    loco_a.forward(60);
    at(322);
    block_a1.free();
    block_a2.reserve();
    sig_a1.green();
    loco_a.speed(70);
    at(525);
    sig_a1.red();
    sig_a2.amber();
    at(628);
    block_a3.reserve();
    block_a2.free();
    loco_a.speed(70);
    at(828);
    block_a4.reserve();
    block_a3.free();
    loco_a.speed(30);
    at(576);
    loco_a.speed(40);
    at(482);
    loco_a.stop();
    // Automation D: Mainline — progressive speed
    block_d1.reserve();
    loco_d.forward(30);
    loco_d.speed(50);
    at(398);
    loco_d.speed(40);
    at(830);
    loco_d.speed(1);
    at(668);
    loco_d.stop();
}
"#,
        "compat-bmrg-no-power",
    );
}

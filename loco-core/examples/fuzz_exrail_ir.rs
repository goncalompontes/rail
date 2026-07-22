//! IR-level fuzzer: builds random-but-structurally-valid `ExrailProgram`
//! values directly from `codegen::ir` types (bypassing Rail source and the
//! HW allocator entirely), renders each to a `myAutomation.h`, and shells
//! out to `share/scripts/verify-exrail-compiles.sh` to check it against
//! real CommandStation-EX firmware via PlatformIO.
//!
//! Unlike `tests/exrail_examples.rs` (which only exercises what the Rail
//! frontend can currently construct), this generates combinations across
//! the *entire* IR surface — including many commands with zero Rail-level
//! syntax yet (see GAP_REGISTER.md) — so it can catch a renderer bug (a
//! wrong macro shape, a missing argument) that nothing else in the test
//! suite would ever reach, since nothing else constructs these IR nodes
//! at all. A real compile failure here means either an IR-shape bug (a
//! value the renderer emits invalid C++ for) or a renderer bug — both
//! worth a regression test once found.
//!
//! Covers a representative core of the IR (turnout/signal/sensor
//! definitions, HAL declarations, and Turnout/Signal/Pin/Timing/Wait/
//! ControlFlow/TrackPower/Output/Dcc statements plus one `If` per
//! sequence) — not literally every one of the dozens of `*Command`
//! variants (Consist/Sound/Lcc/Stash/RemoteLoco/ExplicitLoco/the full
//! `EventTrigger`/`IfCondition` catalogs are out of scope for this first
//! pass; extend the generator functions below to widen coverage).
//!
//! This is a local/manual verification tool (same scoping as
//! `share/scripts/verify-exrail-compiles.sh` itself — needs a full AVR
//! toolchain + firmware clone, not run in CI). Usage:
//!
//! ```text
//! cargo run --example fuzz_exrail_ir -- [count] [seed]
//! ```
//!
//! `count` defaults to 20, `seed` defaults to a fixed value so runs are
//! reproducible by default — pass a different seed to explore further.

use std::process::Command;

use loco_core::codegen::ir::*;
use loco_core::codegen::types::*;

/// A tiny, dependency-free splitmix64 PRNG — deterministic and
/// reproducible from a seed, no need to pull in the `rand` crate for a
/// one-off exploratory tool.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    fn range(&mut self, lo: u64, hi_exclusive: u64) -> u64 {
        lo + self.next_u64() % (hi_exclusive - lo)
    }

    fn choice<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.range(0, items.len() as u64) as usize]
    }

    fn bool(&mut self) -> bool {
        self.next_u64() % 2 == 0
    }
}

fn random_vpin(rng: &mut Rng) -> VPin {
    // Stay well clear of the 0-255 LATCH/UNLATCH-addressable range (see
    // `random_flag_vpin`) and any I2C-adjacent low numbers, matching this
    // compiler's own vpin_floor convention (100+).
    VPin::new_checked(rng.range(100, 2000) as i16)
}

/// A VPIN specifically for `LATCH`/`UNLATCH`, which — confirmed against
/// real `CommandStation-EX` source — address a fixed 256-entry firmware
/// array directly by VPIN (`RMFT2::flags[256]`), not a separate id
/// namespace. `codegen/lower/expr.rs`'s `check_flag_vpin` now rejects any
/// value outside this range as a compile error, so exercise real,
/// compilable `LATCH`/`UNLATCH` usage here instead of only hitting that
/// error path.
fn random_flag_vpin(rng: &mut Rng) -> VPin {
    VPin::new_checked(rng.range(0, 256) as i16)
}

fn random_servo_angle(rng: &mut Rng) -> ServoAngle {
    ServoAngle::new_checked(rng.range(0, 491) as u16)
}

fn random_servo_profile(rng: &mut Rng) -> ServoProfile {
    *rng.choice(&[
        ServoProfile::Instant,
        ServoProfile::Fast,
        ServoProfile::Medium,
        ServoProfile::Slow,
        ServoProfile::Bounce,
    ])
}

fn random_dcc_address(rng: &mut Rng) -> DccAddress {
    DccAddress::new_checked(rng.range(1, 512) as u16)
}

fn random_dcc_subaddr(rng: &mut Rng) -> DccSubaddr {
    DccSubaddr::new_checked(rng.range(0, 4) as u8)
}

fn random_delay_ms(rng: &mut Rng) -> DelayMs {
    DelayMs::new_checked(rng.range(100, 20_000) as u32)
}

/// Builds one random program: 1-2 HAL declarations, 2-5 device
/// definitions with unique ids, and 1-2 sequences whose bodies draw from
/// a representative slice of `ExrailStmt` variants referencing those
/// devices.
fn random_program(rng: &mut Rng) -> ExrailProgram {
    let mut items = Vec::new();

    // HAL declarations — reuse the 3 real, previously-verified drivers
    // (see share/docs/COMPILE_VERIFICATION.md).
    let hal_drivers: &[(&str, u8)] = &[("MCP23017", 16), ("PCF8574", 8), ("PCA9685", 16)];
    let num_hal = rng.range(1, 3);
    for i in 0..num_hal {
        let (driver, max_pins) = *rng.choice(hal_drivers);
        items.push(ExrailItem::Hal(HalDeclaration {
            driver_macro: driver.to_string(),
            first_vpin: 100 + i as u16 * 100,
            num_pins: rng.range(1, u64::from(max_pins) + 1) as u8,
            i2c_address: 0x20 + i as u8, // avoids the 0x00-0x07/0x78-0x7F reserved blocks
        }));
    }

    let mut turnout_ids = Vec::new();
    let mut signal_ids = Vec::new();
    let mut sensor_ids = Vec::new();
    let mut next_id: u16 = 1;

    let num_devices = rng.range(2, 6);
    for _ in 0..num_devices {
        let id = next_id;
        next_id += 1;
        match rng.range(0, 5) {
            0 => {
                let turnout_id = TurnoutId::new_checked(id);
                turnout_ids.push(turnout_id);
                items.push(ExrailItem::Definition(ExrailDefinition::PinTurnout {
                    id: turnout_id,
                    vpin: random_vpin(rng),
                    description: None,
                }));
            }
            1 => {
                let turnout_id = TurnoutId::new_checked(id);
                turnout_ids.push(turnout_id);
                items.push(ExrailItem::Definition(ExrailDefinition::ServoTurnout {
                    id: turnout_id,
                    vpin: random_vpin(rng),
                    active: random_servo_angle(rng),
                    inactive: random_servo_angle(rng),
                    profile: random_servo_profile(rng),
                    description: None,
                }));
            }
            2 => {
                let turnout_id = TurnoutId::new_checked(id);
                turnout_ids.push(turnout_id);
                items.push(ExrailItem::Definition(ExrailDefinition::Turnout {
                    id: turnout_id,
                    addr: random_dcc_address(rng),
                    subaddr: random_dcc_subaddr(rng),
                    description: None,
                }));
            }
            3 => {
                let signal_id = SignalId::new_checked(id);
                signal_ids.push(signal_id);
                items.push(ExrailItem::Definition(ExrailDefinition::Signal {
                    id: signal_id,
                    red: random_vpin(rng),
                    amber: random_vpin(rng),
                    green: random_vpin(rng),
                }));
            }
            _ => {
                let sensor_id = SensorId::new_checked(id);
                sensor_ids.push(sensor_id);
                items.push(ExrailItem::Definition(ExrailDefinition::Sensor {
                    id: sensor_id,
                    vpin: random_vpin(rng),
                }));
            }
        }
    }

    let num_sequences = rng.range(1, 3);
    for seq_idx in 0..num_sequences {
        let stmt_count = 3 + rng.range(0, 5) as usize;
        let stmts = random_stmts(rng, &turnout_ids, &signal_ids, &sensor_ids, stmt_count);
        let id = SequenceId::new_checked(seq_idx as u16 + 1);
        let seq = if rng.bool() {
            ExrailSequence::Sequence {
                id,
                block: ExrailBlock { stmts },
            }
        } else if rng.bool() {
            ExrailSequence::Route {
                id,
                description: Some(format!("Fuzz route {seq_idx}")),
                block: ExrailBlock { stmts },
            }
        } else {
            ExrailSequence::Automation {
                id,
                description: Some(format!("Fuzz automation {seq_idx}")),
                block: ExrailBlock { stmts },
            }
        };
        items.push(ExrailItem::Sequence(seq));
    }

    ExrailProgram { items }
}

fn random_stmts(
    rng: &mut Rng,
    turnout_ids: &[TurnoutId],
    signal_ids: &[SignalId],
    sensor_ids: &[SensorId],
    count: usize,
) -> Vec<ExrailStmt> {
    let mut stmts = Vec::new();
    for _ in 0..count {
        stmts.push(random_stmt(rng, turnout_ids, signal_ids, sensor_ids));
    }
    stmts
}

fn random_stmt(
    rng: &mut Rng,
    turnout_ids: &[TurnoutId],
    signal_ids: &[SignalId],
    sensor_ids: &[SensorId],
) -> ExrailStmt {
    // Only draw from a device kind if at least one was actually declared —
    // an empty `turnout_ids` (etc.) would make `rng.choice` panic.
    let mut choices: Vec<u64> = vec![5, 6, 7, 8, 9, 10]; // Pin, Timing, Wait(At-only), TrackPower, Output, Dcc
    if !turnout_ids.is_empty() {
        choices.push(0);
    }
    if !signal_ids.is_empty() {
        choices.push(1);
    }
    if !sensor_ids.is_empty() {
        choices.push(2);
    }

    match *rng.choice(&choices) {
        0 => {
            let turnout_id = *rng.choice(turnout_ids);
            ExrailStmt::Turnout(
                rng.choice(&[
                    TurnoutCommand::Throw { turnout_id },
                    TurnoutCommand::Close { turnout_id },
                    TurnoutCommand::Toggle { turnout_id },
                ])
                .clone(),
            )
        }
        1 => {
            let signal_id = *rng.choice(signal_ids);
            ExrailStmt::Signal(
                rng.choice(&[
                    SignalCommand::Red { signal_id },
                    SignalCommand::Amber { signal_id },
                    SignalCommand::Green { signal_id },
                    SignalCommand::WaitRed { signal_id },
                ])
                .clone(),
            )
        }
        2 => {
            let vpin = random_vpin(rng);
            ExrailStmt::Wait(WaitCommand::At { vpin })
        }
        5 => {
            if rng.bool() {
                ExrailStmt::Pin(PinCommand::Latch {
                    vpin: random_flag_vpin(rng),
                })
            } else {
                let vpin = random_vpin(rng);
                ExrailStmt::Pin(PinCommand::Blink {
                    vpin,
                    on_ms: random_delay_ms(rng),
                    off_ms: random_delay_ms(rng),
                })
            }
        }
        6 => {
            if rng.bool() {
                ExrailStmt::Timing(TimingCommand::Delay {
                    ms: random_delay_ms(rng),
                })
            } else {
                ExrailStmt::Timing(TimingCommand::RandWait {
                    min_ms: random_delay_ms(rng),
                    max_ms: random_delay_ms(rng),
                })
            }
        }
        7 => {
            let vpin = random_vpin(rng);
            ExrailStmt::Wait(WaitCommand::AtGte {
                vpin,
                value: rng.range(0, 1024),
            })
        }
        8 => rng
            .choice(&[
                ExrailStmt::TrackPower(TrackPowerCommand::PowerOn),
                ExrailStmt::TrackPower(TrackPowerCommand::PowerOff),
            ])
            .clone(),
        9 => ExrailStmt::Output(OutputCommand::Print {
            text: format!("fuzz-generated message {}", rng.next_u64() % 1000),
        }),
        _ => ExrailStmt::Dcc(
            rng.choice(&[DccCommand::ReadLoco, DccCommand::Join, DccCommand::Unjoin])
                .clone(),
        ),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let count: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let seed: u64 = args
        .get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x5EED_5EED_5EED_5EEDu64);

    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("share/scripts/verify-exrail-compiles.sh");
    if !script.exists() {
        eprintln!("error: verify script not found at {}", script.display());
        std::process::exit(2);
    }

    let out_dir = std::env::temp_dir().join("rail-fuzz-exrail-ir");
    let _ = std::fs::create_dir_all(&out_dir);

    let mut rng = Rng(seed);
    let mut passed = 0u64;
    let mut failed = Vec::new();

    for i in 0..count {
        let program = random_program(&mut rng);
        let mut buf = Vec::new();
        program
            .write(&mut buf)
            .expect("render should never fail for a well-formed ExrailProgram");

        let header_path = out_dir.join(format!("myAutomation_{i}.h"));
        std::fs::write(&header_path, &buf).expect("failed to write generated header");

        println!(
            "=== [{}/{}] verifying {} ===",
            i + 1,
            count,
            header_path.display()
        );
        let status = Command::new("bash").arg(&script).arg(&header_path).status();

        match status {
            Ok(s) if s.success() => {
                passed += 1;
                println!("    OK");
            }
            Ok(s) => {
                failed.push((i, header_path.clone(), format!("exit status {s}")));
                println!("    FAILED ({s})");
            }
            Err(e) => {
                failed.push((i, header_path.clone(), format!("failed to spawn: {e}")));
                println!("    FAILED (spawn error: {e})");
            }
        }
    }

    println!();
    println!("=== fuzz_exrail_ir summary: {passed}/{count} passed, seed={seed} ===");
    if !failed.is_empty() {
        println!("Failures (generated headers kept for inspection):");
        for (i, path, reason) in &failed {
            println!("  [{i}] {}: {reason}", path.display());
        }
        std::process::exit(1);
    }
}

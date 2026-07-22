//! EXRAIL C++ header renderer.
//!
//! Renders an [`ExrailProgram`] directly to a `myAutomation.h` C++ header file
//! using `std::io::Write` — no intermediate `String` allocation.
//!
//! The output includes:
//! - `#include "EXRAIL2.h"` preamble
//! - Definition declarations (`PIN_TURNOUT`, `SIGNAL`, etc.)
//! - `SEQUENCE`/`ROUTE`/`AUTOMATION` blocks with instructions
//! - Event handler `ON*` macros
//! - `IF` / `ELSE` / `ENDIF` nested blocks
//!
//! Deliberately **no** `#ifndef`/`#define` include guard, even though this
//! is a `.h` file — unlike an ordinary C++ header, CommandStation-EX's own
//! build re-`#include`s `myAutomation.h` multiple times with different
//! macro definitions active each time (`EXRAILAsserts.h`'s compile-time
//! sequence-duplication/pin-blacklist checks, `EXRAILMacros.h`'s real
//! code-generation pass) — an include guard would make every pass after
//! the first see an empty file, silently defeating those checks or (found
//! via this repo's own IR-level fuzzer against real firmware) breaking
//! the build outright the moment a sequence body uses a macro not given a
//! harmless definition in that pass. Real DCC-EX example files
//! (`myAutomation.example.h`) have no guard either — this matches that
//! convention, not an oversight.

mod definitions;
mod escape;
mod events;
mod statements;

use std::io::Write;
use std::path::Path;

use super::ir::*;

impl ExrailProgram {
    /// Render this EXRAIL program to a C++ header file at `path`.
    ///
    /// Writes directly to the file — no intermediate `String` allocation.
    pub fn write_to_file(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let mut file = std::fs::File::create(path.as_ref())?;
        self.write(&mut file)
    }

    /// Render this EXRAIL program into any `std::io::Write` sink.
    ///
    /// This is the core rendering method. Use it to write to files,
    /// buffers, stdout, or any other `Write` implementation.
    pub fn write(&self, w: &mut impl Write) -> std::io::Result<()> {
        writeln!(w, "#include \"EXRAIL2.h\"")?;
        writeln!(w)?;

        for item in &self.items {
            match item {
                ExrailItem::HalIgnoreDefaults => {
                    writeln!(w, "HAL_IGNORE_DEFAULTS")?;
                }
                ExrailItem::Hal(hal) => {
                    writeln!(
                        w,
                        "HAL({}, {}, {}, 0x{:02X})",
                        hal.driver_macro, hal.first_vpin, hal.num_pins, hal.i2c_address
                    )?;
                }
                ExrailItem::Definition(def) => definitions::render_definition(def, w)?,
                ExrailItem::Sequence(seq) => statements::render_sequence(seq, w)?,
                ExrailItem::EventHandler { trigger, block } => {
                    events::render_event_handler(trigger, block, w)?
                }
            }
        }

        Ok(())
    }
}

/// Real EXRAIL macros (`SERVO_TURNOUT`, `FADE`) splice this directly into
/// `PCA9685::ProfileType::<name>` (see `IO_Servo.h`'s real enum, PascalCase
/// — `Instant`/`Fast`/`Medium`/`Slow`/`Bounce`) — not all-caps, which an
/// earlier version of this function emitted, confirmed broken against real
/// firmware by `examples/fuzz_exrail_ir.rs` (`'BOUNCE' is not a member of
/// 'PCA9685::ProfileType'`).
fn servo_profile_str(profile: ServoProfile) -> &'static str {
    match profile {
        ServoProfile::Instant => "Instant",
        ServoProfile::Fast => "Fast",
        ServoProfile::Medium => "Medium",
        ServoProfile::Slow => "Slow",
        ServoProfile::Bounce => "Bounce",
    }
}

#[cfg(test)]
mod tests {
    use super::super::types::*;
    use super::*;

    #[test]
    fn render_empty_program() {
        let program = ExrailProgram { items: vec![] };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("#include \"EXRAIL2.h\""));
    }

    /// Regression: an earlier version of this renderer wrapped output in
    /// an `#ifndef myAutomation_h` / `#define myAutomation_h` / `#endif`
    /// include guard, matching ordinary C++ header hygiene — but
    /// CommandStation-EX's own build deliberately `#include`s
    /// `myAutomation.h` multiple times with different macro definitions
    /// active per pass (`EXRAILAsserts.h`'s compile-time sequence-
    /// duplication check, `EXRAILMacros.h`'s real code generation). A
    /// guard makes every pass after the first see an empty file — this
    /// was caught for real by `examples/fuzz_exrail_ir.rs`: a generated
    /// `SEQUENCE` containing `JOIN`/`BLINK`/`LATCH`/`UNJOIN` failed to
    /// compile against real CommandStation-EX with
    /// `'compileTimeSequenceList' was not declared in this scope`,
    /// because the guard let the *first* `#include` (the assert pass)
    /// consume the file, forcing raw undefined-macro tokens into a
    /// `constexpr` array initializer. Real DCC-EX example files
    /// (`myAutomation.example.h`) have no guard either.
    #[test]
    fn render_never_emits_an_include_guard() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock { stmts: vec![] },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            !output.contains("#ifndef") && !output.contains("#define myAutomation_h"),
            "renderer must never emit an include guard — myAutomation.h is \
             deliberately #include'd multiple times by CommandStation-EX's \
             own build, got:\n{output}"
        );
    }

    #[test]
    fn render_turnout_definition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::PinTurnout {
                id: TurnoutId::new_checked(1),
                vpin: VPin::new_checked(5),
                description: None,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("PIN_TURNOUT(1, 5)"));
    }

    #[test]
    fn render_hal_declaration() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Hal(HalDeclaration {
                driver_macro: "MCP23017".into(),
                first_vpin: 100,
                num_pins: 16,
                i2c_address: 0x20,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("HAL(MCP23017, 100, 16, 0x20)"),
            "got: {output}"
        );
    }

    #[test]
    fn render_hal_ignore_defaults() {
        let program = ExrailProgram {
            items: vec![ExrailItem::HalIgnoreDefaults],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("HAL_IGNORE_DEFAULTS"), "got: {output}");
    }

    #[test]
    fn render_signal_definition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::Signal {
                id: SignalId::new_checked(23),
                red: VPin::new_checked(23),
                amber: VPin::new_checked(24),
                green: VPin::new_checked(25),
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("SIGNAL(23, 24, 25)"), "got: {output}");
        assert!(
            !output.contains("Standard"),
            "must not render a Rust Debug string, got: {output}"
        );
    }

    #[test]
    fn render_sequence_with_statement() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Throw {
                        turnout_id: TurnoutId::new_checked(1),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("SEQUENCE(1)"));
        assert!(output.contains("  THROW(1)"));
        assert!(output.contains("DONE"));
        assert!(!output.contains("END"));
    }

    #[test]
    fn render_event_handler() {
        let program = ExrailProgram {
            items: vec![ExrailItem::EventHandler {
                trigger: EventTrigger::OnChange {
                    vpin: VPin::new_checked(1),
                },
                block: ExrailBlock { stmts: vec![] },
            }],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ONCHANGE(1)"));
        assert!(output.contains("DONE"));
    }

    /// Part 3 regression: an event handler's block must render its
    /// statements before `DONE`, not the old always-empty stub.
    #[test]
    fn render_event_handler_with_nonempty_block() {
        let program = ExrailProgram {
            items: vec![ExrailItem::EventHandler {
                trigger: EventTrigger::OnSensor {
                    vpin: VPin::new_checked(5),
                },
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Throw {
                        turnout_id: TurnoutId::new_checked(1),
                    })],
                },
            }],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ONSENSOR(5)"), "got: {output}");
        let throw_pos = output
            .find("THROW(1)")
            .expect("expected THROW(1) in output");
        let done_pos = output.rfind("DONE").expect("expected DONE in output");
        assert!(
            throw_pos < done_pos,
            "expected THROW before DONE, got: {output}"
        );
    }

    #[test]
    fn render_if_else() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::If {
                        condition: IfCondition::Active {
                            vpin: VPin::new_checked(1),
                        },
                        then_block: ExrailBlock {
                            stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Throw {
                                turnout_id: TurnoutId::new_checked(1),
                            })],
                        },
                        else_block: ExrailBlock {
                            stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Close {
                                turnout_id: TurnoutId::new_checked(1),
                            })],
                        },
                    }],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("IF(1)"));
        assert!(output.contains("    THROW(1)"));
        assert!(output.contains("ELSE"));
        assert!(output.contains("    CLOSE(1)"));
        assert!(output.contains("ENDIF"));
    }

    #[test]
    fn render_all_definition_kinds() {
        let items = vec![
            ExrailItem::Definition(ExrailDefinition::Turnout {
                id: TurnoutId::new_checked(1),
                addr: DccAddress::new_checked(1),
                subaddr: DccSubaddr::new_checked(0),
                description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::PinTurnout {
                id: TurnoutId::new_checked(2),
                vpin: VPin::new_checked(5),
                description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::ServoTurnout {
                id: TurnoutId::new_checked(3),
                vpin: VPin::new_checked(6),
                active: ServoAngle::new_checked(200),
                inactive: ServoAngle::new_checked(100),
                profile: ServoProfile::Medium,
                description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::Roster {
                id: LocoId::new_checked(1),
                name: "MyLoco".into(),
                functions: String::new(),
            }),
        ];
        let program = ExrailProgram { items };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("TURNOUT(1, 1, 0)"));
        assert!(output.contains("PIN_TURNOUT(2, 5)"));
        assert!(output.contains("SERVO_TURNOUT(3, 6, 200, 100, Medium)"));
        assert!(output.contains("ROSTER(1, \"MyLoco\", \"\")"));
    }

    #[test]
    fn render_ifall_condition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::If {
                        condition: IfCondition::All {
                            vpins: vec![VPin::new_checked(1), VPin::new_checked(2)],
                        },
                        then_block: ExrailBlock { stmts: vec![] },
                        else_block: ExrailBlock { stmts: vec![] },
                    }],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("IF_ALL(1, 2)"));
    }

    #[test]
    fn render_toggle_turnout_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Turnout(TurnoutCommand::Toggle {
                        turnout_id: TurnoutId::new_checked(1),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("TOGGLE_TURNOUT(1)"),
            "Should use TOGGLE_TURNOUT, got: {output}"
        );
    }

    #[test]
    fn render_estop_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::EStopAll)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ESTOP"), "Should use ESTOP");
        assert!(!output.contains("ESTOPALL"), "Should NOT use ESTOPALL");
    }

    #[test]
    fn render_invert_direction_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::Invert)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("INVERT_DIRECTION"),
            "Should use INVERT_DIRECTION"
        );
        assert!(!output.contains("  INVERT\n"), "Should NOT use bare INVERT");
    }

    #[test]
    fn render_save_speed_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::SaveSpeed)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("SAVE_SPEED"), "Should use SAVE_SPEED");
    }

    #[test]
    fn render_restore_speed_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Loco(LocoCommand::RestoreSpeed)],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("RESTORE_SPEED"), "Should use RESTORE_SPEED");
    }

    #[test]
    fn render_extturntable_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::ExtTurntable {
                id: TurntableId::new_checked(1),
                vpin: VPin::new_checked(10),
                home_angle: 0,
                description: None,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("EXTT_TURNTABLE(1, 10, 0)"),
            "Should use EXTT_TURNTABLE"
        );
    }

    #[test]
    fn render_tt_addposition_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(
                ExrailDefinition::AddTurntablePosition {
                    id: TurntableId::new_checked(1),
                    position_id: 0,
                    value: 1,
                    angle: 90,
                    description: None,
                },
            )],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("TT_ADDPOSITION(1, 0, 1, 90)"),
            "Should use TT_ADDPOSITION"
        );
    }

    #[test]
    fn render_withrottle_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::Output(OutputCommand::WithThrottle {
                        text: "test".into(),
                    })],
                },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("WITHROTTLE(\"test\")"),
            "Should use WITHROTTLE"
        );
    }

    #[test]
    fn render_route_with_description() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Route {
                id: SequenceId::new_checked(1),
                description: Some("Coal Yard".into()),
                block: ExrailBlock { stmts: vec![] },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("ROUTE(1, \"Coal Yard\")"),
            "Route should include description"
        );
    }

    #[test]
    fn render_automation_with_description() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Automation {
                id: SequenceId::new_checked(1),
                description: Some("Loop".into()),
                block: ExrailBlock { stmts: vec![] },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("AUTOMATION(1, \"Loop\")"),
            "Automation should include description"
        );
    }

    /// Render a single `ExrailStmt` inside a bare sequence and return the
    /// full output text — helper for the opcode-spelling regression tests
    /// below (COMPILER_REVIEW.md §5.3/§5.5/§5.8).
    fn render_stmt_text(stmt: ExrailStmt) -> String {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock { stmts: vec![stmt] },
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn render_wait_while_red_correct_name() {
        let output = render_stmt_text(ExrailStmt::Wait(WaitCommand::WaitRed {
            signal_id: SignalId::new_checked(1),
        }));
        assert!(output.contains("WAIT_WHILE_RED(1)"), "got: {output}");
        assert!(!output.contains("WAITRED"), "got: {output}");
    }

    #[test]
    fn render_speed_rel_correct_name() {
        let output = render_stmt_text(ExrailStmt::Loco(LocoCommand::SpeedRel { delta: -10 }));
        assert!(output.contains("SPEED_REL(-10)"), "got: {output}");
        assert!(!output.contains("SPEEDREL"), "got: {output}");
    }

    #[test]
    fn render_play_track_correct_name() {
        let output = render_stmt_text(ExrailStmt::Sound(SoundCommand::PlayTrack {
            vpin: VPin::new_checked(1),
            track: 2,
            volume: 3,
        }));
        assert!(output.contains("PLAY_TRACK(1, 2, 3)"), "got: {output}");
        assert!(!output.contains("PLAYTRACK"), "got: {output}");
    }

    #[test]
    fn render_stash_opcodes_correct_names() {
        let pickup = render_stmt_text(ExrailStmt::Stash(StashCommand::PickupStash {
            stash_id: StashId::new_checked(1),
        }));
        assert!(pickup.contains("PICKUP_STASH(1)"), "got: {pickup}");
        let clear = render_stmt_text(ExrailStmt::Stash(StashCommand::ClearStash {
            stash_id: StashId::new_checked(1),
        }));
        assert!(clear.contains("CLEAR_STASH(1)"), "got: {clear}");
        let clear_all = render_stmt_text(ExrailStmt::Stash(StashCommand::ClearAllStash));
        assert!(clear_all.contains("CLEAR_ALL_STASH"), "got: {clear_all}");
        let clear_any = render_stmt_text(ExrailStmt::Stash(StashCommand::ClearAnyStash));
        assert!(clear_any.contains("CLEAR_ANY_STASH"), "got: {clear_any}");
    }

    #[test]
    fn render_lcc_opcodes_correct_names() {
        let send = render_stmt_text(ExrailStmt::Lcc(LccCommand::Send { event_id: 1 }));
        assert!(send.contains("LCC(1)"), "got: {send}");
        let send_sender = render_stmt_text(ExrailStmt::Lcc(LccCommand::SendWithSender {
            sender_id: 1,
            event_id: 2,
        }));
        assert!(send_sender.contains("LCCX(1, 2)"), "got: {send_sender}");
        let acc_on = render_stmt_text(ExrailStmt::Lcc(LccCommand::AccOn { event_id: 1 }));
        assert!(acc_on.contains("ACON(1)"), "got: {acc_on}");
        let acc_off = render_stmt_text(ExrailStmt::Lcc(LccCommand::AccOff { event_id: 1 }));
        assert!(acc_off.contains("ACOF(1)"), "got: {acc_off}");
    }

    #[test]
    fn render_dcc_activate_correct_arity() {
        let output = render_stmt_text(ExrailStmt::Dcc(DccCommand::Activate {
            address: DccAddress::new_checked(1),
            subaddr: DccSubaddr::new_checked(2),
        }));
        assert!(output.contains("ACTIVATE(1, 2)"), "got: {output}");
        assert!(!output.contains("DCC("), "got: {output}");
    }

    #[test]
    fn render_dcc_read_loco_correct_name() {
        let output = render_stmt_text(ExrailStmt::Dcc(DccCommand::ReadLoco));
        assert!(output.contains("READ_LOCO"), "got: {output}");
        assert!(!output.contains("READLOCO"), "got: {output}");
    }

    #[test]
    fn render_pom_correct_arity() {
        let output = render_stmt_text(ExrailStmt::Dcc(DccCommand::Pom { cv: 5, value: 10 }));
        assert!(output.contains("POM(5, 10)"), "got: {output}");
    }

    #[test]
    fn render_route_opcodes_correct_names() {
        let active = render_stmt_text(ExrailStmt::Route(RouteCommand::SetActive {
            route_id: RouteId::new_checked(1),
        }));
        assert!(active.contains("ROUTE_ACTIVE(1)"), "got: {active}");
        assert!(!active.contains("ROUTE(1).ACTIVE"), "got: {active}");
        let caption = render_stmt_text(ExrailStmt::Route(RouteCommand::SetCaption {
            route_id: RouteId::new_checked(1),
            caption: "hi".into(),
        }));
        assert!(
            caption.contains("ROUTE_CAPTION(1, \"hi\")"),
            "got: {caption}"
        );
    }

    #[test]
    fn render_consist_opcodes_correct_arity() {
        let build = render_stmt_text(ExrailStmt::Consist(ConsistCommand::Build {
            loco_id: LocoId::new_checked(1),
        }));
        assert!(build.contains("BUILD_CONSIST(1)"), "got: {build}");
        let brk = render_stmt_text(ExrailStmt::Consist(ConsistCommand::Break));
        assert!(brk.contains("BREAK_CONSIST"), "got: {brk}");
    }

    #[test]
    fn render_ontime_correct_arity() {
        let program = ExrailProgram {
            items: vec![ExrailItem::EventHandler {
                trigger: EventTrigger::OnTime { minute_of_day: 480 },
                block: ExrailBlock { stmts: vec![] },
            }],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ONTIME(480)"), "got: {output}");
    }

    #[test]
    fn render_onclocktime_correct_arity() {
        let program = ExrailProgram {
            items: vec![ExrailItem::EventHandler {
                trigger: EventTrigger::OnClockTime {
                    hours: 8,
                    minutes: 0,
                },
                block: ExrailBlock { stmts: vec![] },
            }],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ONCLOCKTIME(8, 0)"), "got: {output}");
    }

    /// §5.9 regression: a `PRINT` text containing `"` and `\` must render
    /// with those characters escaped, not break out of the C string
    /// literal.
    #[test]
    fn print_text_with_quote_and_backslash_is_escaped() {
        let output = render_stmt_text(ExrailStmt::Output(OutputCommand::Print {
            text: r#"say "hi"\now"#.to_string(),
        }));
        assert!(
            output.contains(r#"PRINT("say \"hi\"\\now")"#),
            "got: {output}"
        );
    }

    /// §5.9 regression: a `ROSTER` name containing a newline must not
    /// produce a raw newline inside the emitted string literal.
    #[test]
    fn roster_name_with_newline_does_not_emit_raw_newline_in_literal() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::Roster {
                id: LocoId::new_checked(1),
                name: "Loco\n1".to_string(),
                functions: "F0".to_string(),
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        let roster_line = output
            .lines()
            .find(|l| l.starts_with("ROSTER("))
            .unwrap_or_else(|| panic!("no ROSTER line in output: {output}"));
        assert!(
            roster_line.contains("Loco\\n1"),
            "expected escaped newline, got: {roster_line}"
        );
    }
}

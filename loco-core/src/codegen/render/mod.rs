//! EXRAIL C++ header renderer.
//!
//! Renders an [`ExrailProgram`] directly to a `myAutomation.h` C++ header file
//! using `std::io::Write` — no intermediate `String` allocation.
//!
//! The output includes:
//! - `#ifndef` / `#define` / `#include "EXRAIL2.h"` preamble
//! - Definition declarations (`PIN_TURNOUT`, `SIGNAL`, etc.)
//! - `SEQUENCE`/`ROUTE`/`AUTOMATION` blocks with instructions
//! - Event handler `ON*` macros
//! - `IF` / `ELSE` / `ENDIF` nested blocks
//! - `#endif` closing guard

mod definitions;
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
        writeln!(w, "#ifndef myAutomation_h")?;
        writeln!(w, "#define myAutomation_h")?;
        writeln!(w, "#include \"EXRAIL2.h\"")?;
        writeln!(w)?;

        for item in &self.items {
            match item {
                ExrailItem::HalIgnoreDefaults => {
                    writeln!(w, "HAL_IGNORE_DEFAULTS")?;
                }
                ExrailItem::Hal(hal) => {
                    writeln!(w, "HAL({}, 0x{:02X}, {}, {})",
                        hal.device_type, hal.address, hal.pin_count, hal.board_number)?;
                }
                ExrailItem::Definition(def) => definitions::render_definition(def, w)?,
                ExrailItem::Sequence(seq) => statements::render_sequence(seq, w)?,
                ExrailItem::EventHandler(handler) => events::render_event_handler(handler, w)?,
            }
        }

        writeln!(w)?;
        writeln!(w, "#endif")?;
        Ok(())
    }
}

fn servo_profile_str(profile: ServoProfile) -> &'static str {
    match profile {
        ServoProfile::Instant => "INSTANT",
        ServoProfile::Fast => "FAST",
        ServoProfile::Medium => "MEDIUM",
        ServoProfile::Slow => "SLOW",
        ServoProfile::Bounce => "BOUNCE",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::types::*;

    #[test]
    fn render_empty_program() {
        let program = ExrailProgram { items: vec![] };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("#ifndef myAutomation_h"));
        assert!(output.contains("#define myAutomation_h"));
        assert!(output.contains("#include \"EXRAIL2.h\""));
        assert!(output.contains("#endif"));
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
    fn render_signal_definition() {
        let program = ExrailProgram {
            items: vec![            ExrailItem::Definition(ExrailDefinition::Signal {
                id: SignalId::new_checked(1),
                kind: SignalKind::Standard,
                vpin: VPin::new_checked(25),
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("SIGNAL(Standard, 25)"));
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
            items: vec![ExrailItem::EventHandler(EventTrigger::OnChange { vpin: VPin::new_checked(1) })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("ONCHANGE(1)"));
        assert!(output.contains("DONE"));
    }

    #[test]
    fn render_if_else() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::If {
                        condition: IfCondition::Active { vpin: VPin::new_checked(1) },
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
                id: TurnoutId::new_checked(1), addr: DccAddress::new_checked(1),
                subaddr: DccSubaddr::new_checked(0), description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::PinTurnout {
                id: TurnoutId::new_checked(2), vpin: VPin::new_checked(5), description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::ServoTurnout {
                id: TurnoutId::new_checked(3), vpin: VPin::new_checked(6),
                active: ServoAngle::new_checked(200), inactive: ServoAngle::new_checked(100),
                profile: ServoProfile::Medium, description: None,
            }),
            ExrailItem::Definition(ExrailDefinition::Roster {
                id: LocoId::new_checked(1), address: 42, name: Some("MyLoco".into()),
            }),
        ];
        let program = ExrailProgram { items };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("TURNOUT(1, 1, 0)"));
        assert!(output.contains("PIN_TURNOUT(2, 5)"));
        assert!(output.contains("SERVO_TURNOUT(3, 6, 200, 100, MEDIUM)"));
        assert!(output.contains("ROSTER(1, 42, \"MyLoco\")"));
    }

    #[test]
    fn render_ifall_condition() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Sequence(ExrailSequence::Sequence {
                id: SequenceId::new_checked(1),
                block: ExrailBlock {
                    stmts: vec![ExrailStmt::If {
                        condition: IfCondition::All {
                            conditions: vec![
                                IfCondition::Active { vpin: VPin::new_checked(1) },
                                IfCondition::Closed { turnout_id: TurnoutId::new_checked(2) },
                            ],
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
        assert!(output.contains("IFALL(ACTIVE(1), CLOSED(2))"));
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
        assert!(output.contains("TOGGLE_TURNOUT(1)"), "Should use TOGGLE_TURNOUT, got: {output}");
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
        assert!(output.contains("INVERT_DIRECTION"), "Should use INVERT_DIRECTION");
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
        assert!(output.contains("EXTT_TURNTABLE(1, 10, 0)"), "Should use EXTT_TURNTABLE");
    }

    #[test]
    fn render_tt_addposition_correct_name() {
        let program = ExrailProgram {
            items: vec![ExrailItem::Definition(ExrailDefinition::AddTurntablePosition {
                id: TurntableId::new_checked(1),
                position_id: 0,
                value: 1,
                angle: 90,
                description: None,
            })],
        };
        let mut buf = Vec::new();
        program.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(output.contains("TT_ADDPOSITION(1, 0, 1, 90)"), "Should use TT_ADDPOSITION");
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
        assert!(output.contains("WITHROTTLE(\"test\")"), "Should use WITHROTTLE");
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
}

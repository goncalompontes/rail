//! EXRAIL text emission pass.
//!
//! Converts a verified [`ExrailProgram`] into EXRAIL text that can be sent to
//! a DCC-EX `CommandStation`.
//!
//! # Usage
//!
//! ```ignore
//! let text = emit(&program)?;
//! ```
//!
//! The emitted text follows the EXRAIL syntax:
//!
//! ```text
//! AUTOMATIC
//!   SET(5)
//!   DELAY(1000)
//! DONE
//!
//! PROCEDURE my_route
//!   THROW(4)
//!   :loop
//!   GOTO(loop)
//! DONE
//! ```

use crate::codegen::exrail::{ExrailCommand, ExrailProgram, ExrailStmt, ExrailValue};
use crate::interner;
use std::fmt::Write;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Errors that can occur during EXRAIL text emission.
#[derive(Debug, Clone, PartialEq)]
pub enum EmitError {
    /// An [`ExrailValue`] could not be formatted as EXRAIL text.
    UnrepresentableValue(String),
}

impl std::fmt::Display for EmitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EmitError::UnrepresentableValue(msg) => {
                write!(f, "unrepresentable EXRAIL value: {msg}")
            }
        }
    }
}

impl std::error::Error for EmitError {}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Emit EXRAIL text from a verified [`ExrailProgram`].
///
/// Returns the complete EXRAIL source text suitable for use in a DCC-EX
/// `myAutomation.h` file, or an [`EmitError`] if a value cannot be rendered.
///
/// # Errors
///
/// Returns [`EmitError::UnrepresentableValue`] if any command argument value
/// cannot be rendered as EXRAIL text.
pub fn emit(program: &ExrailProgram) -> Result<String, EmitError> {
    let mut output = String::new();

    // Emit AUTOMATIC section if present (runs at CommandStation boot).
    if let Some(auto) = &program.automatic {
        emit_procedure_header("AUTOMATIC", None, &mut output);
        emit_procedure_body(&auto.body, &mut output)?;
        writeln!(output).unwrap();
    }

    // Emit each named PROCEDURE.
    for proc in &program.procedures {
        let name = interner::resolve(proc.name);
        emit_procedure_header("PROCEDURE", Some(name), &mut output);
        emit_procedure_body(&proc.body, &mut output)?;
        writeln!(output).unwrap();
    }

    Ok(output)
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Emit the header line for a procedure.
///
/// For `AUTOMATIC` no name is emitted. For `PROCEDURE` the name follows the
/// keyword.
fn emit_procedure_header(keyword: &str, name: Option<&str>, output: &mut String) {
    match name {
        Some(n) => writeln!(output, "{keyword} {n}").unwrap(),
        None => writeln!(output, "{keyword}").unwrap(),
    }
}

/// Emit the body of a procedure — all statements indented by two spaces.
///
/// If the body does not already end with a `Done` command, a `DONE` terminator
/// is appended automatically.
fn emit_procedure_body(body: &[ExrailStmt], output: &mut String) -> Result<(), EmitError> {
    for stmt in body {
        match stmt {
            ExrailStmt::Command(cmd) => {
                let line = emit_command(cmd)?;
                writeln!(output, "  {line}").unwrap();
            }
            ExrailStmt::Label(label) => {
                let label_name = interner::resolve(label.name);
                writeln!(output, "  :{label_name}").unwrap();
            }
        }
    }

    // If the body doesn't already end with `Done`, emit a terminator `DONE`.
    let ends_with_done = body
        .last()
        .is_some_and(|last| matches!(last, ExrailStmt::Command(ExrailCommand::Done)));
    if !ends_with_done {
        writeln!(output, "  DONE").unwrap();
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Command emission
// ---------------------------------------------------------------------------

/// Emit a single [`ExrailCommand`] as EXRAIL text.
fn emit_command(cmd: &ExrailCommand) -> Result<String, EmitError> {
    match cmd {
        ExrailCommand::Set(val) => Ok(format!("SET({})", emit_value(val))),
        ExrailCommand::Reset(val) => Ok(format!("RESET({})", emit_value(val))),
        ExrailCommand::Wait(val) => Ok(format!("DELAY({})", emit_value(val))),

        // --- Signals ---
        ExrailCommand::SignalRed(val) => Ok(format!("RED({})", emit_value(val))),
        ExrailCommand::SignalAmber(val) => Ok(format!("AMBER({})", emit_value(val))),
        ExrailCommand::SignalGreen(val) => Ok(format!("GREEN({})", emit_value(val))),
        ExrailCommand::SignalIsRed(val) => Ok(format!("ISRED({})", emit_value(val))),
        ExrailCommand::SignalIsAmber(val) => Ok(format!("ISAMBER({})", emit_value(val))),
        ExrailCommand::SignalIsGreen(val) => Ok(format!("ISGREEN({})", emit_value(val))),

        // --- Turnouts ---
        ExrailCommand::TurnoutThrow(val) => Ok(format!("THROW({})", emit_value(val))),
        ExrailCommand::TurnoutClose(val) => Ok(format!("CLOSE({})", emit_value(val))),
        ExrailCommand::TurnoutIsThrown(val) => Ok(format!("ISTHROWN({})", emit_value(val))),
        ExrailCommand::TurnoutIsClosed(val) => Ok(format!("ISCLOSED({})", emit_value(val))),

        // --- Sensors ---
        ExrailCommand::SensorActive(val) => Ok(format!("SENSOR({})", emit_value(val))),
        ExrailCommand::SensorNotActive(val) => Ok(format!("NSENSOR({})", emit_value(val))),

        // --- Loco control ---
        ExrailCommand::LocoSpeed(val) => Ok(format!("SPEED({})", emit_value(val))),
        ExrailCommand::LocoFwd(val) => Ok(format!("FWD({})", emit_value(val))),
        ExrailCommand::LocoRev(val) => Ok(format!("REV({})", emit_value(val))),
        ExrailCommand::LocoStop => Ok("STOP".to_string()),

        // --- Control flow ---
        ExrailCommand::Goto(val) => Ok(format!("GOTO({})", emit_value(val))),
        ExrailCommand::IfNot(cond, body) => {
            let mut s = format!("IFNOT({}", emit_value(cond));
            for stmt in body {
                match stmt {
                    ExrailStmt::Command(c) => {
                        write!(s, ", {}", emit_command(c)?).unwrap();
                    }
                    ExrailStmt::Label(l) => {
                        write!(s, ", :{}", interner::resolve(l.name)).unwrap();
                    }
                }
            }
            s.push(')');
            Ok(s)
        }
        ExrailCommand::Done => Ok("DONE".to_string()),
    }
}

// ---------------------------------------------------------------------------
// Value emission
// ---------------------------------------------------------------------------

/// Emit an [`ExrailValue`] as EXRAIL text.
fn emit_value(val: &ExrailValue) -> String {
    match val {
        ExrailValue::Int(n) | ExrailValue::Pin(n) => n.to_string(),
        ExrailValue::Bool(true) => "1".to_string(),
        ExrailValue::Bool(false) => "0".to_string(),
        ExrailValue::LabelRef(spur) => {
            let name = interner::resolve(*spur);
            name.to_string()
        }
        ExrailValue::String(spur) => {
            let name = interner::resolve(*spur);
            format!("\"{name}\"")
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codegen::exrail::{ExrailCommand, ExrailLabel, ExrailProcedure, ExrailProgram, ExrailStmt, ExrailValue};
    use crate::interner;

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    fn pin(n: u64) -> ExrailValue {
        ExrailValue::Pin(n)
    }

    fn val(n: u64) -> ExrailValue {
        ExrailValue::Int(n)
    }

    /// Assert that `emit(&prog)` returns the expected text (trimmed for
    /// whitespace-insensitive comparison).
    fn assert_emit(prog: &ExrailProgram, expected: &str) {
        let result = emit(prog).unwrap();
        assert_eq!(result, expected, "emitted text does not match expected");
    }

    // -----------------------------------------------------------------------
    // Empty program
    // -----------------------------------------------------------------------

    #[test]
    fn empty_program_emits_empty_string() {
        let prog = ExrailProgram {
            procedures: vec![],
            automatic: None,
        };
        let result = emit(&prog).unwrap();
        assert!(result.is_empty(), "empty program should produce empty string");
    }

    // -----------------------------------------------------------------------
    // Single procedure, single command
    // -----------------------------------------------------------------------

    #[test]
    fn single_procedure_with_set() {
        let prog = ExrailProgram {
            procedures: vec![ExrailProcedure {
                name: interner::intern("test_seq"),
                body: vec![ExrailStmt::Command(ExrailCommand::Set(pin(5)))],
            }],
            automatic: None,
        };

        let expected = "PROCEDURE test_seq\n  SET(5)\n  DONE\n\n";
        assert_emit(&prog, expected);
    }

    // -----------------------------------------------------------------------
    // Automatic section
    // -----------------------------------------------------------------------

    #[test]
    fn automatic_section_only() {
        let prog = ExrailProgram {
            procedures: vec![],
            automatic: Some(ExrailProcedure {
                name: interner::intern("autostart"),
                body: vec![
                    ExrailStmt::Command(ExrailCommand::Set(pin(3))),
                    ExrailStmt::Command(ExrailCommand::Wait(val(1000))),
                    ExrailStmt::Command(ExrailCommand::Reset(pin(3))),
                    ExrailStmt::Command(ExrailCommand::Done),
                ],
            }),
        };

        let expected = "AUTOMATIC\n  SET(3)\n  DELAY(1000)\n  RESET(3)\n  DONE\n\n";
        assert_emit(&prog, expected);
    }

    #[test]
    fn automatic_and_procedures() {
        let prog = ExrailProgram {
            procedures: vec![ExrailProcedure {
                name: interner::intern("my_seq"),
                body: vec![ExrailStmt::Command(ExrailCommand::Set(pin(5)))],
            }],
            automatic: Some(ExrailProcedure {
                name: interner::intern("autostart"),
                body: vec![ExrailStmt::Command(ExrailCommand::Done)],
            }),
        };

        let expected = "AUTOMATIC\n  DONE\n\nPROCEDURE my_seq\n  SET(5)\n  DONE\n\n";
        assert_emit(&prog, expected);
    }

    // -----------------------------------------------------------------------
    // Labels
    // -----------------------------------------------------------------------

    #[test]
    fn procedure_with_label() {
        let prog = ExrailProgram {
            procedures: vec![ExrailProcedure {
                name: interner::intern("looper"),
                body: vec![
                    ExrailStmt::Label(ExrailLabel {
                        name: interner::intern("top"),
                    }),
                    ExrailStmt::Command(ExrailCommand::Set(pin(1))),
                    ExrailStmt::Command(ExrailCommand::Goto(ExrailValue::LabelRef(
                        interner::intern("top"),
                    ))),
                    ExrailStmt::Command(ExrailCommand::Done),
                ],
            }],
            automatic: None,
        };

        let expected = "PROCEDURE looper\n  :top\n  SET(1)\n  GOTO(top)\n  DONE\n\n";
        assert_emit(&prog, expected);
    }

    #[test]
    fn procedure_without_done_gets_terminator() {
        // body has no Done command — emitter adds DONE automatically
        let prog = ExrailProgram {
            procedures: vec![ExrailProcedure {
                name: interner::intern("auto_term"),
                body: vec![ExrailStmt::Command(ExrailCommand::Set(pin(1)))],
            }],
            automatic: None,
        };

        let expected = "PROCEDURE auto_term\n  SET(1)\n  DONE\n\n";
        assert_emit(&prog, expected);
    }

    // -----------------------------------------------------------------------
    // All command variants
    // -----------------------------------------------------------------------

    #[test]
    fn all_command_variants_emit_correct_text() {
        let cases: &[(ExrailCommand, &str)] = &[
            (ExrailCommand::Set(val(1)), "SET(1)"),
            (ExrailCommand::Reset(val(2)), "RESET(2)"),
            (ExrailCommand::Wait(val(500)), "DELAY(500)"),
            (ExrailCommand::SignalRed(pin(10)), "RED(10)"),
            (ExrailCommand::SignalAmber(pin(11)), "AMBER(11)"),
            (ExrailCommand::SignalGreen(pin(12)), "GREEN(12)"),
            (ExrailCommand::SignalIsRed(pin(13)), "ISRED(13)"),
            (ExrailCommand::SignalIsAmber(pin(14)), "ISAMBER(14)"),
            (ExrailCommand::SignalIsGreen(pin(15)), "ISGREEN(15)"),
            (ExrailCommand::TurnoutThrow(pin(2)), "THROW(2)"),
            (ExrailCommand::TurnoutClose(pin(3)), "CLOSE(3)"),
            (ExrailCommand::TurnoutIsThrown(pin(4)), "ISTHROWN(4)"),
            (ExrailCommand::TurnoutIsClosed(pin(5)), "ISCLOSED(5)"),
            (ExrailCommand::SensorActive(val(42)), "SENSOR(42)"),
            (ExrailCommand::SensorNotActive(val(99)), "NSENSOR(99)"),
            (ExrailCommand::LocoSpeed(val(30)), "SPEED(30)"),
            (ExrailCommand::LocoFwd(val(50)), "FWD(50)"),
            (ExrailCommand::LocoRev(val(20)), "REV(20)"),
            (ExrailCommand::LocoStop, "STOP"),
            (
                ExrailCommand::Goto(ExrailValue::LabelRef(interner::intern("end"))),
                "GOTO(end)",
            ),
            (ExrailCommand::Done, "DONE"),
        ];

        for (cmd, expected_text) in cases {
            let result = emit_command(cmd).unwrap();
            assert_eq!(
                result, *expected_text,
                "emit_command({cmd:?}) produced unexpected output"
            );
        }
    }

    // -----------------------------------------------------------------------
    // IfNot with body
    // -----------------------------------------------------------------------

    #[test]
    fn ifnot_with_body() {
        let cmd = ExrailCommand::IfNot(
            pin(42),
            vec![
                ExrailStmt::Command(ExrailCommand::TurnoutThrow(pin(2))),
                ExrailStmt::Command(ExrailCommand::Set(pin(5))),
            ],
        );
        let result = emit_command(&cmd).unwrap();
        assert_eq!(result, "IFNOT(42, THROW(2), SET(5))");
    }

    #[test]
    fn ifnot_with_label_in_body() {
        let cmd = ExrailCommand::IfNot(
            pin(7),
            vec![
                ExrailStmt::Label(ExrailLabel {
                    name: interner::intern("skip"),
                }),
                ExrailStmt::Command(ExrailCommand::Set(pin(1))),
            ],
        );
        let result = emit_command(&cmd).unwrap();
        assert_eq!(result, "IFNOT(7, :skip, SET(1))");
    }

    #[test]
    fn ifnot_empty_body() {
        let cmd = ExrailCommand::IfNot(pin(3), vec![]);
        let result = emit_command(&cmd).unwrap();
        assert_eq!(result, "IFNOT(3)");
    }

    // -----------------------------------------------------------------------
    // Value emission
    // -----------------------------------------------------------------------

    #[test]
    fn emit_value_int() {
        assert_eq!(emit_value(&ExrailValue::Int(42)), "42");
    }

    #[test]
    fn emit_value_bool() {
        assert_eq!(emit_value(&ExrailValue::Bool(true)), "1");
        assert_eq!(emit_value(&ExrailValue::Bool(false)), "0");
    }

    #[test]
    fn emit_value_pin() {
        assert_eq!(emit_value(&ExrailValue::Pin(13)), "13");
    }

    #[test]
    fn emit_value_label_ref() {
        let spur = interner::intern("main_loop");
        assert_eq!(
            emit_value(&ExrailValue::LabelRef(spur)),
            "main_loop"
        );
    }

    #[test]
    fn emit_value_string() {
        let spur = interner::intern("hello world");
        assert_eq!(
            emit_value(&ExrailValue::String(spur)),
            "\"hello world\""
        );
    }

    // -----------------------------------------------------------------------
    // Multiple procedures
    // -----------------------------------------------------------------------

    #[test]
    fn multiple_procedures() {
        let prog = ExrailProgram {
            procedures: vec![
                ExrailProcedure {
                    name: interner::intern("seq_a"),
                    body: vec![ExrailStmt::Command(ExrailCommand::Set(pin(1)))],
                },
                ExrailProcedure {
                    name: interner::intern("seq_b"),
                    body: vec![ExrailStmt::Command(ExrailCommand::Reset(pin(2)))],
                },
            ],
            automatic: None,
        };

        let expected = "PROCEDURE seq_a\n  SET(1)\n  DONE\n\nPROCEDURE seq_b\n  RESET(2)\n  DONE\n\n";
        assert_emit(&prog, expected);
    }

    // -----------------------------------------------------------------------
    // Full program (automatic + procedures + labels)
    // -----------------------------------------------------------------------

    #[test]
    fn full_program() {
        // Simulates a Rail program with:
        //   AUTOMATIC — startup init
        //   PROCEDURE crossing — sensor-driven crossing logic with a loop label

        let auto_body = vec![
            ExrailStmt::Command(ExrailCommand::LocoSpeed(val(0))),
            ExrailStmt::Command(ExrailCommand::Done),
        ];

        let crossing_body = vec![
            ExrailStmt::Command(ExrailCommand::Set(pin(13))),
            ExrailStmt::Command(ExrailCommand::Wait(val(2000))),
            ExrailStmt::Command(ExrailCommand::Reset(pin(13))),
            ExrailStmt::Command(ExrailCommand::IfNot(
                pin(42),
                vec![ExrailStmt::Command(ExrailCommand::TurnoutThrow(pin(2)))],
            )),
            ExrailStmt::Label(ExrailLabel {
                name: interner::intern("loop"),
            }),
            ExrailStmt::Command(ExrailCommand::Goto(ExrailValue::LabelRef(
                interner::intern("loop"),
            ))),
            ExrailStmt::Command(ExrailCommand::Done),
        ];

        let prog = ExrailProgram {
            procedures: vec![ExrailProcedure {
                name: interner::intern("crossing"),
                body: crossing_body,
            }],
            automatic: Some(ExrailProcedure {
                name: interner::intern("autostart"),
                body: auto_body,
            }),
        };

        let expected = "\
AUTOMATIC
  SPEED(0)
  DONE

PROCEDURE crossing
  SET(13)
  DELAY(2000)
  RESET(13)
  IFNOT(42, THROW(2))
  :loop
  GOTO(loop)
  DONE

";
        assert_emit(&prog, expected);
    }

    // -----------------------------------------------------------------------
    // Error case: EmitError display
    // -----------------------------------------------------------------------

    #[test]
    fn emit_error_display() {
        let err = EmitError::UnrepresentableValue("bad data".to_string());
        let msg = format!("{err}");
        assert!(
            msg.contains("bad data"),
            "error display should contain the message: {msg}"
        );
        assert!(
            msg.contains("unrepresentable"),
            "error display should indicate the error type: {msg}"
        );
    }

    #[test]
    fn emit_error_clone_and_eq() {
        let a = EmitError::UnrepresentableValue("xyz".to_string());
        let b = a.clone();
        assert_eq!(a, b);
    }
}

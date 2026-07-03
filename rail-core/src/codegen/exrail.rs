//! EXRAIL typed intermediate representation (IR).
//!
//! This module defines the data structures that represent a compiled Rail
//! program in EXRAIL form. The IR is the output of codegen lowering and the
//! input to textual EXRAIL emission.
//!
//! # Structure
//!
//! - [`ExrailProgram`] — top-level program with named procedures and an
//!   optional automatic (startup) section.
//! - [`ExrailProcedure`] — a single named sequence of statements.
//! - [`ExrailStmt`] — either a command or a label.
//! - [`ExrailCommand`] — an executable EXRAIL operation.
//! - [`ExrailValue`] — an argument to a command (integer, pin, label ref, etc.).
//! - [`ExrailLabel`] — a named jump target.

use lasso::Spur;

// ---------------------------------------------------------------------------
// Value types
// ---------------------------------------------------------------------------

/// A typed value that can appear as an argument to an EXRAIL command.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExrailValue {
    /// Unsigned integer literal (e.g. speed, delay ms).
    Int(u64),
    /// Boolean literal.
    Bool(bool),
    /// Pin / address / VPIN reference.
    Pin(u64),
    /// Reference to a label by its interned name.
    LabelRef(Spur),
    /// Interned string value (e.g. for PRINT, MESSAGE).
    String(Spur),
}

/// A named label within a procedure body.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExrailLabel {
    pub name: Spur,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// An EXRAIL command generated from Rail intrinsics and control flow.
///
/// Each variant maps to one or more EXRAIL opcodes. The initial set covers
/// intrinsic operations (sensors, signals, turnouts, locos) plus control-flow
/// primitives.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExrailCommand {
    /// `SET(pin)` — Drive a digital output HIGH.
    Set(ExrailValue),
    /// `RESET(pin)` — Drive a digital output LOW.
    Reset(ExrailValue),
    /// `DELAY(ms)` — Non-blocking wait for `ms` milliseconds.
    Wait(ExrailValue),

    // --- Signals ---
    /// `RED(pin)` — Set signal to red aspect.
    SignalRed(ExrailValue),
    /// `AMBER(pin)` — Set signal to amber aspect.
    SignalAmber(ExrailValue),
    /// `GREEN(pin)` — Set signal to green aspect.
    SignalGreen(ExrailValue),
    /// `IFRED(signal)` — True if signal is red.
    SignalIsRed(ExrailValue),
    /// `IFAMBER(signal)` — True if signal is amber.
    SignalIsAmber(ExrailValue),
    /// `IFGREEN(signal)` — True if signal is green.
    SignalIsGreen(ExrailValue),

    // --- Turnouts ---
    /// `THROW(pin)` — Throw (switch) a turnout.
    TurnoutThrow(ExrailValue),
    /// `CLOSE(pin)` — Close a turnout.
    TurnoutClose(ExrailValue),
    /// `IFTHROWN(turnout)` — True if turnout is thrown.
    TurnoutIsThrown(ExrailValue),
    /// `IFCLOSED(turnout)` — True if turnout is closed.
    TurnoutIsClosed(ExrailValue),

    // --- Sensors ---
    /// `IF(vpin)` — True if sensor is active.
    SensorActive(ExrailValue),
    /// `IFNOT(vpin)` — True if sensor is NOT active.
    SensorNotActive(ExrailValue),

    // --- Loco control ---
    /// `SPEED(cab, speed)` — Set loco speed.
    LocoSpeed(ExrailValue),
    /// `FWD(cab)` — Set loco direction forward.
    LocoFwd(ExrailValue),
    /// `REV(cab)` — Set loco direction reverse.
    LocoRev(ExrailValue),
    /// `STOP()` — Stop all loco movement (speed = 0).
    LocoStop,

    // --- Control flow ---
    /// `GOTO(label)` — Unconditional jump to a label.
    Goto(ExrailValue),
    /// `IFNOT(vpin) { ... }` — Conditional block; executes body when sensor is
    /// NOT active.
    IfNot(ExrailValue, Vec<ExrailStmt>),
    /// `DONE` — Procedure terminator.
    Done,
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

/// A statement appearing inside an [`ExrailProcedure`] body.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ExrailStmt {
    /// An executable command.
    Command(ExrailCommand),
    /// A named jump target.
    Label(ExrailLabel),
}

// ---------------------------------------------------------------------------
// Procedures
// ---------------------------------------------------------------------------

/// A named EXRAIL procedure (sequence / route / automation).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExrailProcedure {
    /// Interned procedure name.
    pub name: Spur,
    /// Ordered list of statements in the procedure body.
    pub body: Vec<ExrailStmt>,
}

// ---------------------------------------------------------------------------
// Program
// ---------------------------------------------------------------------------

/// A complete EXRAIL program, ready for textual emission.
///
/// Contains zero or more named procedures and an optional automatic (startup)
/// block that runs when the `CommandStation` boots.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExrailProgram {
    /// Named procedures (SEQUENCE, ROUTE, AUTOMATION).
    pub procedures: Vec<ExrailProcedure>,
    /// Optional AUTOSTART procedure executed at boot.
    pub automatic: Option<ExrailProcedure>,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interner;

    // -----------------------------------------------------------------------
    // ExrailValue construction
    // -----------------------------------------------------------------------

    #[test]
    fn value_int_construction() {
        let v = ExrailValue::Int(42);
        assert_eq!(v, ExrailValue::Int(42));
    }

    #[test]
    fn value_bool_construction() {
        let v = ExrailValue::Bool(true);
        assert_eq!(v, ExrailValue::Bool(true));
    }

    #[test]
    fn value_pin_construction() {
        let v = ExrailValue::Pin(13);
        assert_eq!(v, ExrailValue::Pin(13));
    }

    #[test]
    fn value_label_ref_construction() {
        let spur = interner::intern("loop");
        let v = ExrailValue::LabelRef(spur);
        assert_eq!(v, ExrailValue::LabelRef(spur));
    }

    #[test]
    fn value_string_construction() {
        let spur = interner::intern("hello");
        let v = ExrailValue::String(spur);
        assert_eq!(v, ExrailValue::String(spur));
    }

    #[test]
    fn value_debug_output() {
        let v = ExrailValue::Int(42);
        let debug = format!("{v:?}");
        assert!(debug.contains("42"), "Debug output should contain value: {debug}");

        let v = ExrailValue::Pin(7);
        let debug = format!("{v:?}");
        assert!(debug.contains("Pin"), "Debug output should contain variant name: {debug}");
        assert!(debug.contains('7'), "Debug output should contain pin number: {debug}");
    }

    #[test]
    fn value_clone() {
        let a = ExrailValue::Int(99);
        #[allow(clippy::clone_on_copy)]
        let b = a.clone();
        assert_eq!(a, b);
    }

    // -----------------------------------------------------------------------
    // ExrailLabel construction
    // -----------------------------------------------------------------------

    #[test]
    fn label_construction() {
        let spur = interner::intern("main_loop");
        let label = ExrailLabel { name: spur };
        assert_eq!(label.name, spur);
    }

    #[test]
    fn label_debug_output() {
        let spur = interner::intern("start");
        let label = ExrailLabel { name: spur };
        let debug = format!("{label:?}");
        assert!(debug.contains("name:"), "Debug output should contain field name: {debug}");
        assert!(debug.contains("Spur"), "Debug output should contain Spur: {debug}");
    }

    #[test]
    fn label_clone() {
        let a = ExrailLabel {
            name: interner::intern("a"),
        };
        let b = a.clone();
        assert_eq!(a, b);
    }

    // -----------------------------------------------------------------------
    // ExrailCommand construction
    // -----------------------------------------------------------------------

    fn pin(n: u64) -> ExrailValue {
        ExrailValue::Pin(n)
    }

    fn val(n: u64) -> ExrailValue {
        ExrailValue::Int(n)
    }

    #[test]
    fn command_set() {
        let cmd = ExrailCommand::Set(pin(5));
        assert_eq!(cmd, ExrailCommand::Set(pin(5)));
    }

    #[test]
    fn command_reset() {
        let cmd = ExrailCommand::Reset(pin(3));
        assert_eq!(cmd, ExrailCommand::Reset(pin(3)));
    }

    #[test]
    fn command_wait() {
        let cmd = ExrailCommand::Wait(val(1000));
        assert_eq!(cmd, ExrailCommand::Wait(val(1000)));
    }

    #[test]
    fn command_signal_red() {
        let cmd = ExrailCommand::SignalRed(pin(10));
        assert_eq!(cmd, ExrailCommand::SignalRed(pin(10)));
    }

    #[test]
    fn command_signal_amber() {
        let cmd = ExrailCommand::SignalAmber(pin(10));
        assert_eq!(cmd, ExrailCommand::SignalAmber(pin(10)));
    }

    #[test]
    fn command_signal_green() {
        let cmd = ExrailCommand::SignalGreen(pin(10));
        assert_eq!(cmd, ExrailCommand::SignalGreen(pin(10)));
    }

    #[test]
    fn command_signal_is_red() {
        let cmd = ExrailCommand::SignalIsRed(pin(10));
        assert_eq!(cmd, ExrailCommand::SignalIsRed(pin(10)));
    }

    #[test]
    fn command_signal_is_amber() {
        let cmd = ExrailCommand::SignalIsAmber(pin(10));
        assert_eq!(cmd, ExrailCommand::SignalIsAmber(pin(10)));
    }

    #[test]
    fn command_signal_is_green() {
        let cmd = ExrailCommand::SignalIsGreen(pin(10));
        assert_eq!(cmd, ExrailCommand::SignalIsGreen(pin(10)));
    }

    #[test]
    fn command_turnout_throw() {
        let cmd = ExrailCommand::TurnoutThrow(pin(2));
        assert_eq!(cmd, ExrailCommand::TurnoutThrow(pin(2)));
    }

    #[test]
    fn command_turnout_close() {
        let cmd = ExrailCommand::TurnoutClose(pin(2));
        assert_eq!(cmd, ExrailCommand::TurnoutClose(pin(2)));
    }

    #[test]
    fn command_turnout_is_thrown() {
        let cmd = ExrailCommand::TurnoutIsThrown(pin(2));
        assert_eq!(cmd, ExrailCommand::TurnoutIsThrown(pin(2)));
    }

    #[test]
    fn command_turnout_is_closed() {
        let cmd = ExrailCommand::TurnoutIsClosed(pin(2));
        assert_eq!(cmd, ExrailCommand::TurnoutIsClosed(pin(2)));
    }

    #[test]
    fn command_sensor_active() {
        let cmd = ExrailCommand::SensorActive(pin(42));
        assert_eq!(cmd, ExrailCommand::SensorActive(pin(42)));
    }

    #[test]
    fn command_sensor_not_active() {
        let cmd = ExrailCommand::SensorNotActive(pin(42));
        assert_eq!(cmd, ExrailCommand::SensorNotActive(pin(42)));
    }

    #[test]
    fn command_loco_speed() {
        let cmd = ExrailCommand::LocoSpeed(val(30));
        assert_eq!(cmd, ExrailCommand::LocoSpeed(val(30)));
    }

    #[test]
    fn command_loco_fwd() {
        let cmd = ExrailCommand::LocoFwd(val(50));
        assert_eq!(cmd, ExrailCommand::LocoFwd(val(50)));
    }

    #[test]
    fn command_loco_rev() {
        let cmd = ExrailCommand::LocoRev(val(20));
        assert_eq!(cmd, ExrailCommand::LocoRev(val(20)));
    }

    #[test]
    fn command_loco_stop() {
        let cmd = ExrailCommand::LocoStop;
        assert_eq!(cmd, ExrailCommand::LocoStop);
    }

    #[test]
    fn command_goto() {
        let spur = interner::intern("end");
        let cmd = ExrailCommand::Goto(ExrailValue::LabelRef(spur));
        assert_eq!(cmd, ExrailCommand::Goto(ExrailValue::LabelRef(spur)));
    }

    #[test]
    fn command_if_not() {
        let body = vec![
            ExrailStmt::Command(ExrailCommand::Set(pin(13))),
            ExrailStmt::Command(ExrailCommand::Wait(val(500))),
            ExrailStmt::Command(ExrailCommand::Reset(pin(13))),
        ];
        let cmd = ExrailCommand::IfNot(pin(42), body.clone());
        assert_eq!(cmd, ExrailCommand::IfNot(pin(42), body));
    }

    #[test]
    fn command_done() {
        let cmd = ExrailCommand::Done;
        assert_eq!(cmd, ExrailCommand::Done);
    }

    #[test]
    fn command_debug_output() {
        let cmd = ExrailCommand::Set(pin(5));
        let debug = format!("{cmd:?}");
        assert!(debug.contains("Set"), "Debug output should contain variant: {debug}");
        assert!(debug.contains('5'), "Debug output should contain pin: {debug}");

        let cmd = ExrailCommand::LocoStop;
        let debug = format!("{cmd:?}");
        assert!(debug.contains("LocoStop"), "Debug output should contain LocoStop: {debug}");
    }

    #[test]
    fn command_clone() {
        let a = ExrailCommand::Set(pin(1));
        let b = a.clone();
        assert_eq!(a, b);

        let a = ExrailCommand::IfNot(pin(2), vec![ExrailStmt::Command(ExrailCommand::Done)]);
        let b = a.clone();
        assert_eq!(a, b);
    }

    // -----------------------------------------------------------------------
    // ExrailStmt construction
    // -----------------------------------------------------------------------

    #[test]
    fn stmt_command_variant() {
        let stmt = ExrailStmt::Command(ExrailCommand::Done);
        assert_eq!(stmt, ExrailStmt::Command(ExrailCommand::Done));
    }

    #[test]
    fn stmt_label_variant() {
        let label = ExrailLabel {
            name: interner::intern("loop"),
        };
        let stmt = ExrailStmt::Label(label.clone());
        assert_eq!(stmt, ExrailStmt::Label(label));
    }

    #[test]
    fn stmt_debug_output() {
        let stmt = ExrailStmt::Command(ExrailCommand::LocoStop);
        let debug = format!("{stmt:?}");
        assert!(debug.contains("LocoStop"), "Debug should show variant content: {debug}");
    }

    #[test]
    fn stmt_clone() {
        let a = ExrailStmt::Command(ExrailCommand::Done);
        let b = a.clone();
        assert_eq!(a, b);
    }

    // -----------------------------------------------------------------------
    // ExrailProcedure construction
    // -----------------------------------------------------------------------

    #[test]
    fn procedure_construction() {
        let name = interner::intern("my_sequence");
        let body = vec![
            ExrailStmt::Command(ExrailCommand::Set(pin(5))),
            ExrailStmt::Command(ExrailCommand::Wait(val(2000))),
            ExrailStmt::Command(ExrailCommand::Reset(pin(5))),
            ExrailStmt::Command(ExrailCommand::Done),
        ];
        let proc = ExrailProcedure { name, body };

        assert_eq!(proc.name, interner::intern("my_sequence"));
        assert_eq!(proc.body.len(), 4);
    }

    #[test]
    fn procedure_empty_body() {
        let proc = ExrailProcedure {
            name: interner::intern("empty"),
            body: vec![],
        };
        assert!(proc.body.is_empty());
    }

    #[test]
    fn procedure_debug_output() {
        let proc = ExrailProcedure {
            name: interner::intern("test_proc"),
            body: vec![ExrailStmt::Command(ExrailCommand::Done)],
        };
        let debug = format!("{proc:?}");
        assert!(debug.contains("name:"), "Debug should contain name field: {debug}");
        assert!(debug.contains("Done"), "Debug should contain Done: {debug}");
        assert!(debug.contains("ExrailProcedure"), "Debug should contain type name: {debug}");
    }

    #[test]
    fn procedure_clone() {
        let a = ExrailProcedure {
            name: interner::intern("p"),
            body: vec![ExrailStmt::Command(ExrailCommand::Done)],
        };
        let b = a.clone();
        assert_eq!(a, b);
    }

    // -----------------------------------------------------------------------
    // ExrailProgram construction
    // -----------------------------------------------------------------------

    #[test]
    fn program_with_procedures_only() {
        let p1 = ExrailProcedure {
            name: interner::intern("seq_1"),
            body: vec![ExrailStmt::Command(ExrailCommand::Done)],
        };
        let p2 = ExrailProcedure {
            name: interner::intern("seq_2"),
            body: vec![ExrailStmt::Command(ExrailCommand::Done)],
        };
        let prog = ExrailProgram {
            procedures: vec![p1, p2],
            automatic: None,
        };

        assert_eq!(prog.procedures.len(), 2);
        assert!(prog.automatic.is_none());
    }

    #[test]
    fn program_with_automatic() {
        let p = ExrailProcedure {
            name: interner::intern("main_seq"),
            body: vec![ExrailStmt::Command(ExrailCommand::Done)],
        };
        let auto = ExrailProcedure {
            name: interner::intern("autostart"),
            body: vec![
                ExrailStmt::Command(ExrailCommand::LocoSpeed(val(0))),
                ExrailStmt::Command(ExrailCommand::Done),
            ],
        };
        let prog = ExrailProgram {
            procedures: vec![p],
            automatic: Some(auto),
        };

        assert_eq!(prog.procedures.len(), 1);
        assert!(prog.automatic.is_some());
    }

    #[test]
    fn program_empty() {
        let prog = ExrailProgram {
            procedures: vec![],
            automatic: None,
        };
        assert!(prog.procedures.is_empty());
        assert!(prog.automatic.is_none());
    }

    #[test]
    fn program_debug_output() {
        let p = ExrailProcedure {
            name: interner::intern("seq_1"),
            body: vec![ExrailStmt::Command(ExrailCommand::Done)],
        };
        let prog = ExrailProgram {
            procedures: vec![p],
            automatic: None,
        };
        let debug = format!("{prog:?}");
        assert!(debug.contains("procedures"), "Debug should contain 'procedures': {debug}");
        assert!(debug.contains("ExrailProgram"), "Debug should contain type name: {debug}");
    }

    #[test]
    fn program_clone() {
        let p = ExrailProcedure {
            name: interner::intern("p"),
            body: vec![],
        };
        let a = ExrailProgram {
            procedures: vec![p],
            automatic: None,
        };
        let b = a.clone();
        assert_eq!(a, b);
    }

    // -----------------------------------------------------------------------
    // Round-trip via Debug: construct → Debug → verify key content present
    // -----------------------------------------------------------------------

    #[test]
    fn round_trip_command_variants_in_debug() {
        // Comprehensive check that every command variant appears in Debug
        let variants: &[(ExrailCommand, &str)] = &[
            (ExrailCommand::Set(pin(1)), "Set"),
            (ExrailCommand::Reset(pin(1)), "Reset"),
            (ExrailCommand::Wait(val(100)), "Wait"),
            (ExrailCommand::SignalRed(pin(1)), "SignalRed"),
            (ExrailCommand::SignalAmber(pin(1)), "SignalAmber"),
            (ExrailCommand::SignalGreen(pin(1)), "SignalGreen"),
            (ExrailCommand::SignalIsRed(pin(1)), "SignalIsRed"),
            (ExrailCommand::SignalIsAmber(pin(1)), "SignalIsAmber"),
            (ExrailCommand::SignalIsGreen(pin(1)), "SignalIsGreen"),
            (ExrailCommand::TurnoutThrow(pin(1)), "TurnoutThrow"),
            (ExrailCommand::TurnoutClose(pin(1)), "TurnoutClose"),
            (ExrailCommand::TurnoutIsThrown(pin(1)), "TurnoutIsThrown"),
            (ExrailCommand::TurnoutIsClosed(pin(1)), "TurnoutIsClosed"),
            (ExrailCommand::SensorActive(pin(1)), "SensorActive"),
            (ExrailCommand::SensorNotActive(pin(1)), "SensorNotActive"),
            (ExrailCommand::LocoSpeed(val(10)), "LocoSpeed"),
            (ExrailCommand::LocoFwd(val(30)), "LocoFwd"),
            (ExrailCommand::LocoRev(val(30)), "LocoRev"),
            (ExrailCommand::LocoStop, "LocoStop"),
            (ExrailCommand::Goto(ExrailValue::LabelRef(interner::intern("x"))), "Goto"),
            (ExrailCommand::Done, "Done"),
        ];

        for (cmd, expected) in variants {
            let debug = format!("{cmd:?}");
            assert!(
                debug.contains(expected),
                "Expected Debug output for {expected} to contain variant name, got: {debug}"
            );
        }

        // IfNot with body
        let ifnot = ExrailCommand::IfNot(
            pin(5),
            vec![ExrailStmt::Command(ExrailCommand::Set(pin(6)))],
        );
        let debug = format!("{ifnot:?}");
        assert!(debug.contains("IfNot"), "IfNot variant should appear: {debug}");
    }

    #[test]
    fn round_trip_all_value_variants_in_debug() {
        let values: &[(ExrailValue, &str)] = &[
            (ExrailValue::Int(42), "42"),
            (ExrailValue::Bool(true), "true"),
            (ExrailValue::Pin(7), "7"),
            (
                ExrailValue::LabelRef(interner::intern("end")),
                "LabelRef",
            ),
            (
                ExrailValue::String(interner::intern("hello")),
                "String",
            ),
        ];

        for (val, expected) in values {
            let debug = format!("{val:?}");
            assert!(
                debug.contains(expected),
                "Expected Debug output to contain {expected}, got: {debug}"
            );
        }
    }

    // -----------------------------------------------------------------------
    // Integration: build a realistic program
    // -----------------------------------------------------------------------

    #[test]
    fn build_realistic_program() {
        // Simulate: Rail program with a turnout + sensor crossing pattern:
        //
        // SEQUENCE(1)
        //   SET(13)              // Turn on LED
        //   DELAY(2000)
        //   RESET(13)            // Turn off LED
        //   IFNOT(42)
        //     THROW(2)           // Throw turnout
        //   DONE                 // end of SEQ
        //
        // AUTOSTART
        //   SPEED(0)             // Start with loco stopped
        // DONE

        let label = ExrailLabel {
            name: interner::intern("loop"),
        };

        let body = vec![
            ExrailStmt::Command(ExrailCommand::Set(pin(13))),
            ExrailStmt::Command(ExrailCommand::Wait(val(2000))),
            ExrailStmt::Command(ExrailCommand::Reset(pin(13))),
            ExrailStmt::Command(ExrailCommand::IfNot(
                pin(42),
                vec![ExrailStmt::Command(ExrailCommand::TurnoutThrow(pin(2)))],
            )),
            ExrailStmt::Label(label),
            ExrailStmt::Command(ExrailCommand::Done),
        ];

        let seq = ExrailProcedure {
            name: interner::intern("crossing_1"),
            body,
        };

        let auto = ExrailProcedure {
            name: interner::intern("autostart"),
            body: vec![
                ExrailStmt::Command(ExrailCommand::LocoSpeed(val(0))),
                ExrailStmt::Command(ExrailCommand::Done),
            ],
        };

        let prog = ExrailProgram {
            procedures: vec![seq],
            automatic: Some(auto),
        };

        assert_eq!(prog.procedures.len(), 1);
        assert!(prog.automatic.is_some());
        assert_eq!(prog.procedures[0].body.len(), 6);

        // Verify each statement type in the procedure body
        match &prog.procedures[0].body[0] {
            ExrailStmt::Command(ExrailCommand::Set(_)) => {} // ok
            _ => panic!("Expected Set command"),
        }
        match &prog.procedures[0].body[4] {
            ExrailStmt::Label(l) => assert_eq!(l.name, interner::intern("loop")),
            ExrailStmt::Command(_) => panic!("Expected Label"),
        }
        match &prog.procedures[0].body[5] {
            ExrailStmt::Command(ExrailCommand::Done) => {} // ok
            _ => panic!("Expected Done"),
        }
    }
}

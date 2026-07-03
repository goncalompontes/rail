//! EXRAIL IR verifier.
//!
//! Validates that an [`ExrailProgram`] is well-formed before text emission.
//! Catches miscompilation errors such as:
//!
//! - Missing or misplaced `DONE` terminators
//! - Undefined or duplicate labels
//! - Type mismatches in command arguments
//! - Empty procedure bodies
//!
//! # Usage
//!
//! ```ignore
//! let verifier = ExrailVerify::new();
//! let errors = verifier.verify(&program);
//! assert!(errors.is_empty(), "verification failed: {errors:?}");
//! ```

use std::collections::HashSet;

use super::exrail::{
    ExrailCommand, ExrailProcedure, ExrailProgram, ExrailStmt, ExrailValue,
};

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Errors that can occur during EXRAIL verification.
#[derive(Debug, Clone, PartialEq)]
pub enum ExrailVerifyError {
    /// A GOTO references a label that doesn't exist in the procedure.
    UndefinedLabel(Spur),
    /// A label is defined more than once in the same procedure.
    DuplicateLabel(Spur),
    /// A command value has an incompatible type.
    TypeMismatch {
        /// The type that was expected (e.g. `"Pin"`, `"Int"`, `"LabelRef"`).
        expected: &'static str,
        /// The actual type found (e.g. `"Bool"`, `"LabelRef"`).
        found: &'static str,
    },
    /// A command has the wrong number of arguments.
    WrongArgumentCount {
        /// Number of arguments the command requires.
        expected: usize,
        /// Number of arguments actually provided.
        found: usize,
    },
    /// `DONE` is not the last statement in the procedure.
    DoneNotLast,
    /// Procedure is missing the `DONE` terminator.
    MissingDone,
    /// Procedure body is empty (no statements at all).
    EmptyProcedure,
    /// An invalid or unrecognised command was encountered.
    InvalidCommand(String),
}

use lasso::Spur;

impl std::fmt::Display for ExrailVerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExrailVerifyError::UndefinedLabel(label) => {
                write!(
                    f,
                    "UndefinedLabel: GOTO targets undefined label `{label:?}`"
                )
            }
            ExrailVerifyError::DuplicateLabel(label) => {
                write!(f, "DuplicateLabel: label `{label:?}` is defined more than once")
            }
            ExrailVerifyError::TypeMismatch { expected, found } => {
                write!(f, "TypeMismatch: expected {expected}, found {found}")
            }
            ExrailVerifyError::WrongArgumentCount { expected, found } => {
                write!(
                    f,
                    "WrongArgumentCount: expected {expected} argument(s), got {found}"
                )
            }
            ExrailVerifyError::DoneNotLast => {
                write!(f, "DoneNotLast: statements found after DONE terminator")
            }
            ExrailVerifyError::MissingDone => {
                write!(f, "MissingDone: procedure is missing a DONE terminator")
            }
            ExrailVerifyError::EmptyProcedure => {
                write!(f, "EmptyProcedure: procedure body is empty")
            }
            ExrailVerifyError::InvalidCommand(msg) => {
                write!(f, "InvalidCommand: {msg}")
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Verifier
// ---------------------------------------------------------------------------

/// Verifies that an [`ExrailProgram`] is well-formed before text emission.
///
/// Follows the same pattern as [`MirVerify`] in the MIR optimizer but operates
/// on the EXRAIL IR instead.
#[derive(Debug, Default)]
pub struct ExrailVerify;

impl ExrailVerify {
    /// Create a new [`ExrailVerify`] instance.
    #[must_use]
    pub fn new() -> Self {
        ExrailVerify
    }

    /// Verify an entire [`ExrailProgram`].
    ///
    /// Returns a list of errors found.  An empty list means the program passed
    /// all checks.
    #[must_use]
    pub fn verify(&self, program: &ExrailProgram) -> Vec<ExrailVerifyError> {
        let mut errors = Vec::new();

        for proc in &program.procedures {
            errors.extend(Self::verify_procedure(proc));
        }

        if let Some(auto) = &program.automatic {
            errors.extend(Self::verify_procedure(auto));
        }

        errors
    }

    // ------------------------------------------------------------------
    // Procedure-level checks
    // ------------------------------------------------------------------

    fn verify_procedure(proc: &ExrailProcedure) -> Vec<ExrailVerifyError> {
        let mut errors = Vec::new();

        // --- Empty body ---
        if proc.body.is_empty() {
            errors.push(ExrailVerifyError::EmptyProcedure);
            return errors;
        }

        // --- Collect labels (including those nested inside IfNot) ---
        let mut seen_labels: HashSet<Spur> = HashSet::new();
        let mut duplicate_labels: HashSet<Spur> = HashSet::new();
        Self::collect_labels(&proc.body, &mut seen_labels, &mut duplicate_labels);

        for &dup in &duplicate_labels {
            errors.push(ExrailVerifyError::DuplicateLabel(dup));
        }

        // --- Body structure (Done placement) ---
        errors.extend(Self::verify_body_structure(&proc.body));

        // --- Goto target validity ---
        Self::verify_goto_targets(&proc.body, &seen_labels, &mut errors);

        // --- Command type-checking (recurses into IfNot bodies) ---
        Self::verify_commands_in_body(&proc.body, &mut errors);

        errors
    }

    // ------------------------------------------------------------------
    // Label collection
    // ------------------------------------------------------------------

    /// Recursively collect all label names in a body (including `IfNot` nested
    /// bodies).  EXRAIL labels occupy a single flat namespace per procedure.
    fn collect_labels(
        body: &[ExrailStmt],
        seen: &mut HashSet<Spur>,
        duplicates: &mut HashSet<Spur>,
    ) {
        for stmt in body {
            match stmt {
                ExrailStmt::Label(label) => {
                    if !seen.insert(label.name) {
                        duplicates.insert(label.name);
                    }
                }
                ExrailStmt::Command(ExrailCommand::IfNot(_, inner)) => {
                    Self::collect_labels(inner, seen, duplicates);
                }
                ExrailStmt::Command(_) => {}
            }
        }
    }

    // ------------------------------------------------------------------
    // Body structure (Done placement)
    // ------------------------------------------------------------------

    /// Check that `DONE` appears exactly once as the very last statement.
    fn verify_body_structure(body: &[ExrailStmt]) -> Vec<ExrailVerifyError> {
        let mut errors = Vec::new();

        // Count Done occurrences and find the last one.
        let mut done_count = 0;
        let mut last_done_index = None;

        for (i, stmt) in body.iter().enumerate() {
            if let ExrailStmt::Command(ExrailCommand::Done) = stmt {
                done_count += 1;
                last_done_index = Some(i);
            }
        }

        if done_count == 0 {
            errors.push(ExrailVerifyError::MissingDone);
        } else if done_count > 1 || last_done_index != Some(body.len() - 1) {
            // Done must appear exactly once as the very last statement.
            // Multiple Dones or a Done followed by more statements is invalid.
            errors.push(ExrailVerifyError::DoneNotLast);
        }

        errors
    }

    // ------------------------------------------------------------------
    // Goto target validation
    // ------------------------------------------------------------------

    /// Check that every `GOTO(LabelRef(name))` targets an existing label.
    fn verify_goto_targets(
        body: &[ExrailStmt],
        labels: &HashSet<Spur>,
        errors: &mut Vec<ExrailVerifyError>,
    ) {
        for stmt in body {
            match stmt {
                ExrailStmt::Command(ExrailCommand::Goto(ExrailValue::LabelRef(target))) => {
                    if !labels.contains(target) {
                        errors.push(ExrailVerifyError::UndefinedLabel(*target));
                    }
                }
                // Non-LabelRef Goto values are caught by type checking.
                // Recurse into IfNot bodies.
                ExrailStmt::Command(ExrailCommand::IfNot(_, inner)) => {
                    Self::verify_goto_targets(inner, labels, errors);
                }
                _ => {}
            }
        }
    }

    // ------------------------------------------------------------------
    // Command type checking
    // ------------------------------------------------------------------

    /// Recursively verify commands in a body (including `IfNot` inner bodies).
    fn verify_commands_in_body(body: &[ExrailStmt], errors: &mut Vec<ExrailVerifyError>) {
        for stmt in body {
            if let ExrailStmt::Command(cmd) = stmt {
                errors.extend(Self::verify_command(cmd));
                if let ExrailCommand::IfNot(_, inner) = cmd {
                    Self::verify_commands_in_body(inner, errors);
                }
            }
        }
    }

    /// Check a single command for argument type and count validity.
    fn verify_command(cmd: &ExrailCommand) -> Vec<ExrailVerifyError> {
        let mut errors = Vec::new();

        match cmd {
            // --- Zero-argument commands ---
            ExrailCommand::LocoStop | ExrailCommand::Done => {
                // Arity is enforced by the Rust type system: these variants
                // carry no data, so they always have exactly 0 arguments.
            }

            // --- Pin-or-Int commands (Set/Reset/signals/turnouts/sensors) ---
            ExrailCommand::Set(v)
            | ExrailCommand::Reset(v)
            | ExrailCommand::SignalRed(v)
            | ExrailCommand::SignalAmber(v)
            | ExrailCommand::SignalGreen(v)
            | ExrailCommand::SignalIsRed(v)
            | ExrailCommand::SignalIsAmber(v)
            | ExrailCommand::SignalIsGreen(v)
            | ExrailCommand::TurnoutThrow(v)
            | ExrailCommand::TurnoutClose(v)
            | ExrailCommand::TurnoutIsThrown(v)
            | ExrailCommand::TurnoutIsClosed(v)
            | ExrailCommand::SensorActive(v)
            | ExrailCommand::SensorNotActive(v) => {
                if let Some(err) = Self::verify_value_type(v, "PinOrInt") {
                    errors.push(err);
                }
            }

            // --- Int-only commands (Wait, LocoSpeed, LocoFwd, LocoRev) ---
            ExrailCommand::Wait(v)
            | ExrailCommand::LocoSpeed(v)
            | ExrailCommand::LocoFwd(v)
            | ExrailCommand::LocoRev(v) => {
                if let Some(err) = Self::verify_value_type(v, "Int") {
                    errors.push(err);
                }
            }

            // --- LabelRef-only command (Goto) ---
            ExrailCommand::Goto(v) => {
                if let Some(err) = Self::verify_value_type(v, "LabelRef") {
                    errors.push(err);
                }
            }

            // --- Conditional (IfNot) ---
            ExrailCommand::IfNot(v, _) => {
                // For MVP, just check the condition is not a LabelRef.
                if let Some(err) = Self::verify_value_type(v, "NotLabelRef") {
                    errors.push(err);
                }
            }
        }

        errors
    }

    // ------------------------------------------------------------------
    // Value type checking
    // ------------------------------------------------------------------

    /// Check that an [`ExrailValue`] matches an expected type category.
    ///
    /// Returns `Some(ExrailVerifyError::TypeMismatch)` if the value is not
    /// compatible with the expected category.
    fn verify_value_type(
        val: &ExrailValue,
        expected: &str,
    ) -> Option<ExrailVerifyError> {
        let found = Self::value_type_name(val);

        match expected {
            "Int" => {
                if found != "Int" {
                    return Some(ExrailVerifyError::TypeMismatch {
                        expected: "Int",
                        found,
                    });
                }
            }
            "PinOrInt" => {
                if !matches!(found, "Pin" | "Int") {
                    return Some(ExrailVerifyError::TypeMismatch {
                        expected: "Pin or Int",
                        found,
                    });
                }
            }
            "Pin" => {
                if found != "Pin" {
                    return Some(ExrailVerifyError::TypeMismatch {
                        expected: "Pin",
                        found,
                    });
                }
            }
            "LabelRef" => {
                if found != "LabelRef" {
                    return Some(ExrailVerifyError::TypeMismatch {
                        expected: "LabelRef",
                        found,
                    });
                }
            }
            "NotLabelRef" if found == "LabelRef" => {
                return Some(ExrailVerifyError::TypeMismatch {
                    expected: "non-LabelRef",
                    found,
                });
            }
            _ => {
                // Unknown expected category — skip check.
            }
        }

        None
    }

    /// Return a human-readable type name for an [`ExrailValue`].
    fn value_type_name(val: &ExrailValue) -> &'static str {
        match val {
            ExrailValue::Int(_) => "Int",
            ExrailValue::Bool(_) => "Bool",
            ExrailValue::Pin(_) => "Pin",
            ExrailValue::LabelRef(_) => "LabelRef",
            ExrailValue::String(_) => "String",
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interner;
    use crate::codegen::exrail::{
        ExrailCommand, ExrailLabel, ExrailProcedure, ExrailProgram, ExrailStmt, ExrailValue,
    };

    // ------------------------------------------------------------------
    // Helpers
    // ------------------------------------------------------------------

    fn pin(n: u64) -> ExrailValue {
        ExrailValue::Pin(n)
    }

    fn int_val(n: u64) -> ExrailValue {
        ExrailValue::Int(n)
    }

    fn label_ref(name: &str) -> ExrailValue {
        ExrailValue::LabelRef(interner::intern(name))
    }

    fn label(name: &str) -> ExrailStmt {
        ExrailStmt::Label(ExrailLabel {
            name: interner::intern(name),
        })
    }

    fn cmd(c: ExrailCommand) -> ExrailStmt {
        ExrailStmt::Command(c)
    }

    fn proc_with_body(body: Vec<ExrailStmt>) -> ExrailProcedure {
        ExrailProcedure {
            name: interner::intern("test_proc"),
            body,
        }
    }

    fn program_with(procedures: Vec<ExrailProcedure>, automatic: Option<ExrailProcedure>) -> ExrailProgram {
        ExrailProgram { procedures, automatic }
    }

    // ------------------------------------------------------------------
    // Error Display
    // ------------------------------------------------------------------

    #[test]
    fn error_display_undefined_label() {
        let label = interner::intern("missing");
        let err = ExrailVerifyError::UndefinedLabel(label);
        let msg = err.to_string();
        assert!(msg.contains("UndefinedLabel"), "{msg}");
        // Spur display is the numeric ID, not the interned string
        assert!(msg.contains("Spur"), "{msg}");
    }

    #[test]
    fn error_display_duplicate_label() {
        let label = interner::intern("dup");
        let err = ExrailVerifyError::DuplicateLabel(label);
        let msg = err.to_string();
        assert!(msg.contains("DuplicateLabel"), "{msg}");
    }

    #[test]
    fn error_display_type_mismatch() {
        let err = ExrailVerifyError::TypeMismatch {
            expected: "Pin",
            found: "Bool",
        };
        let msg = err.to_string();
        assert!(msg.contains("TypeMismatch"), "{msg}");
        assert!(msg.contains("Pin"), "{msg}");
        assert!(msg.contains("Bool"), "{msg}");
    }

    #[test]
    fn error_display_done_not_last() {
        let err = ExrailVerifyError::DoneNotLast;
        assert!(err.to_string().contains("DoneNotLast"));
    }

    #[test]
    fn error_display_missing_done() {
        let err = ExrailVerifyError::MissingDone;
        assert!(err.to_string().contains("MissingDone"));
    }

    #[test]
    fn error_display_empty_procedure() {
        let err = ExrailVerifyError::EmptyProcedure;
        assert!(err.to_string().contains("EmptyProcedure"));
    }

    // ------------------------------------------------------------------
    // Happy path
    // ------------------------------------------------------------------

    #[test]
    fn happy_path_single_procedure() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(pin(5))),
            cmd(ExrailCommand::Wait(int_val(1000))),
            cmd(ExrailCommand::Reset(pin(5))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn happy_path_with_automatic() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(pin(1))),
            cmd(ExrailCommand::Done),
        ]);
        let auto = ExrailProcedure {
            name: interner::intern("autostart"),
            body: vec![
                cmd(ExrailCommand::LocoSpeed(int_val(0))),
                cmd(ExrailCommand::Done),
            ],
        };
        let prog = program_with(vec![proc], Some(auto));
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn happy_path_with_goto_and_label() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(pin(13))),
            cmd(ExrailCommand::Goto(label_ref("end"))),
            label("end"),
            cmd(ExrailCommand::Reset(pin(13))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn happy_path_ifnot_with_nested_commands() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::IfNot(
                pin(42),
                vec![
                    cmd(ExrailCommand::TurnoutThrow(pin(2))),
                    cmd(ExrailCommand::Set(pin(5))),
                ],
            )),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn happy_path_multiple_procedures() {
        let p1 = ExrailProcedure {
            name: interner::intern("seq_1"),
            body: vec![cmd(ExrailCommand::Done)],
        };
        let p2 = ExrailProcedure {
            name: interner::intern("seq_2"),
            body: vec![cmd(ExrailCommand::Done)],
        };
        let prog = program_with(vec![p1, p2], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    // ------------------------------------------------------------------
    // Empty procedure
    // ------------------------------------------------------------------

    #[test]
    fn empty_procedure_yields_error() {
        let proc = proc_with_body(vec![]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0], ExrailVerifyError::EmptyProcedure);
    }

    // ------------------------------------------------------------------
    // Missing Done
    // ------------------------------------------------------------------

    #[test]
    fn missing_done_yields_error() {
        let proc = proc_with_body(vec![cmd(ExrailCommand::Set(pin(1)))]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0], ExrailVerifyError::MissingDone);
    }

    // ------------------------------------------------------------------
    // Done not last
    // ------------------------------------------------------------------

    #[test]
    fn done_not_last_yields_error() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Done),
            cmd(ExrailCommand::Set(pin(1))),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0], ExrailVerifyError::DoneNotLast);
    }

    #[test]
    fn done_twice_with_trailing_statement() {
        // Two Dones + trailing statement: should report DoneNotLast
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Done),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.contains(&ExrailVerifyError::DoneNotLast));
    }

    // ------------------------------------------------------------------
    // Duplicate label
    // ------------------------------------------------------------------

    #[test]
    fn duplicate_label_yields_error() {
        let dup = interner::intern("loop");
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(pin(1))),
            ExrailStmt::Label(ExrailLabel { name: dup }),
            cmd(ExrailCommand::Wait(int_val(100))),
            ExrailStmt::Label(ExrailLabel { name: dup }),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::DuplicateLabel(dup)),
            "expected DuplicateLabel, got: {errors:?}"
        );
    }

    // ------------------------------------------------------------------
    // Undefined label (Goto target)
    // ------------------------------------------------------------------

    #[test]
    fn undefined_label_yields_error() {
        let missing = interner::intern("nowhere");
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Goto(ExrailValue::LabelRef(missing))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::UndefinedLabel(missing)),
            "expected UndefinedLabel, got: {errors:?}"
        );
    }

    #[test]
    fn goto_in_ifnot_body_with_undefined_label() {
        let missing = interner::intern("missing");
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::IfNot(
                pin(1),
                vec![cmd(ExrailCommand::Goto(ExrailValue::LabelRef(missing)))],
            )),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::UndefinedLabel(missing)),
            "expected UndefinedLabel, got: {errors:?}"
        );
    }

    // ------------------------------------------------------------------
    // Type mismatch
    // ------------------------------------------------------------------

    #[test]
    fn goto_with_int_yields_type_mismatch() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Goto(int_val(42))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "LabelRef",
                found: "Int",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn goto_with_bool_yields_type_mismatch() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Goto(ExrailValue::Bool(true))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "LabelRef",
                found: "Bool",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn set_with_bool_yields_type_mismatch() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(ExrailValue::Bool(true))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "Pin or Int",
                found: "Bool",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn wait_with_label_ref_yields_type_mismatch() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Wait(label_ref("loop"))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "Int",
                found: "LabelRef",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn ifnot_with_label_ref_yields_type_mismatch() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::IfNot(label_ref("loop"), vec![])),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "non-LabelRef",
                found: "LabelRef",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn loco_speed_with_pin_yields_type_mismatch() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::LocoSpeed(pin(5))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "Int",
                found: "Pin",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    // ------------------------------------------------------------------
    // Multiple errors
    // ------------------------------------------------------------------

    #[test]
    fn multiple_errors_in_one_procedure() {
        // Procedure with:
        //   - empty body (but we need at least one struct check)
        //   - missing Done
        //   - type mismatch (Set with Bool)
        //   - undefined label
        let missing_label = interner::intern("nope");
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(ExrailValue::Bool(false))),
            cmd(ExrailCommand::Goto(ExrailValue::LabelRef(missing_label))),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);

        assert!(errors.contains(&ExrailVerifyError::MissingDone), "{errors:?}");
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "Pin or Int",
                found: "Bool",
            }),
            "{errors:?}"
        );
        assert!(
            errors.contains(&ExrailVerifyError::UndefinedLabel(missing_label)),
            "{errors:?}"
        );
    }

    // ------------------------------------------------------------------
    // All command variant type checks
    // ------------------------------------------------------------------

    /// Helper: verify that a command with an Int value passes type checking.
    fn command_with_int_pass(com: ExrailCommand) {
        let proc = proc_with_body(vec![cmd(com), cmd(ExrailCommand::Done)]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected pass, got: {errors:?}");
    }

    /// Helper: verify that a command with a `LabelRef` value fails type checking.
    fn command_with_label_ref_fails(com: ExrailCommand) {
        let proc = proc_with_body(vec![cmd(com), cmd(ExrailCommand::Done)]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        let type_err = errors.iter().any(|e| matches!(e, ExrailVerifyError::TypeMismatch { .. }));
        assert!(type_err, "expected TypeMismatch, got: {errors:?}");
    }

    #[test]
    fn all_pin_or_int_commands_accept_int() {
        let cases = vec![
            ExrailCommand::Set(int_val(1)),
            ExrailCommand::Reset(int_val(1)),
            ExrailCommand::SignalRed(int_val(1)),
            ExrailCommand::SignalAmber(int_val(1)),
            ExrailCommand::SignalGreen(int_val(1)),
            ExrailCommand::SignalIsRed(int_val(1)),
            ExrailCommand::SignalIsAmber(int_val(1)),
            ExrailCommand::SignalIsGreen(int_val(1)),
            ExrailCommand::TurnoutThrow(int_val(1)),
            ExrailCommand::TurnoutClose(int_val(1)),
            ExrailCommand::TurnoutIsThrown(int_val(1)),
            ExrailCommand::TurnoutIsClosed(int_val(1)),
            ExrailCommand::SensorActive(int_val(1)),
            ExrailCommand::SensorNotActive(int_val(1)),
        ];
        for case in cases {
            command_with_int_pass(case);
        }
    }

    #[test]
    fn all_pin_or_int_commands_reject_label_ref() {
        let cases = vec![
            ExrailCommand::Set(label_ref("x")),
            ExrailCommand::Reset(label_ref("x")),
            ExrailCommand::SignalRed(label_ref("x")),
            ExrailCommand::SignalAmber(label_ref("x")),
            ExrailCommand::SignalGreen(label_ref("x")),
            ExrailCommand::SignalIsRed(label_ref("x")),
            ExrailCommand::SignalIsAmber(label_ref("x")),
            ExrailCommand::SignalIsGreen(label_ref("x")),
            ExrailCommand::TurnoutThrow(label_ref("x")),
            ExrailCommand::TurnoutClose(label_ref("x")),
            ExrailCommand::TurnoutIsThrown(label_ref("x")),
            ExrailCommand::TurnoutIsClosed(label_ref("x")),
            ExrailCommand::SensorActive(label_ref("x")),
            ExrailCommand::SensorNotActive(label_ref("x")),
        ];
        for case in cases {
            command_with_label_ref_fails(case);
        }
    }

    // ------------------------------------------------------------------
    // Realistic program (from exrail.rs `build_realistic_program`)
    // ------------------------------------------------------------------

    #[test]
    fn verify_realistic_program() {
        // Replicates the `build_realistic_program` test from exrail.rs
        // with an added label and GOTO to test all features.
        let body = vec![
            cmd(ExrailCommand::Set(pin(13))),
            cmd(ExrailCommand::Wait(int_val(2000))),
            cmd(ExrailCommand::Reset(pin(13))),
            cmd(ExrailCommand::IfNot(
                pin(42),
                vec![cmd(ExrailCommand::TurnoutThrow(pin(2)))],
            )),
            label("loop"),
            cmd(ExrailCommand::Goto(label_ref("loop"))),
            cmd(ExrailCommand::Done),
        ];

        let seq = ExrailProcedure {
            name: interner::intern("crossing_1"),
            body,
        };

        let auto = ExrailProcedure {
            name: interner::intern("autostart"),
            body: vec![
                cmd(ExrailCommand::LocoSpeed(int_val(0))),
                cmd(ExrailCommand::Done),
            ],
        };

        let prog = ExrailProgram {
            procedures: vec![seq],
            automatic: Some(auto),
        };

        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    // ------------------------------------------------------------------
    // Edge cases
    // ------------------------------------------------------------------

    #[test]
    fn only_done_is_valid() {
        let proc = proc_with_body(vec![cmd(ExrailCommand::Done)]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "a procedure with only DONE is valid");
    }

    #[test]
    fn program_with_no_procedures_is_valid() {
        let prog = program_with(vec![], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "a program with no procedures is valid");
    }

    #[test]
    fn label_before_done_is_valid() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(pin(1))),
            label("end"),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "label before DONE is valid: {errors:?}");
    }

    #[test]
    fn string_value_in_set_is_rejected() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::Set(ExrailValue::String(interner::intern("foo")))),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(
            errors.contains(&ExrailVerifyError::TypeMismatch {
                expected: "Pin or Int",
                found: "String",
            }),
            "expected TypeMismatch, got: {errors:?}"
        );
    }

    #[test]
    fn loco_stop_no_args_is_valid() {
        let proc = proc_with_body(vec![
            cmd(ExrailCommand::LocoStop),
            cmd(ExrailCommand::Done),
        ]);
        let prog = program_with(vec![proc], None);
        let verifier = ExrailVerify::new();
        let errors = verifier.verify(&prog);
        assert!(errors.is_empty(), "LocoStop with no args is valid: {errors:?}");
    }
}

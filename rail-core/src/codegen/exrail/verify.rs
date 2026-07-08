//! EXRAIL program verifier.
//!
//! Validates an `ExrailProgram` for semantic correctness:
//!
//! - **Pass 1:** Collect defined entities and detect duplicates.
//! - **Pass 2:** Walk sequences — validate references, operand ranges,
//!   structure (dead code, empty sequences), and CALL/RETURN depth.
//! - **Pass 3:** Walk event handlers — validate handler sequence references.
//! - **Pass 4:** Check program size against bytecode limits.

use crate::codegen::exrail::ir::{
    Definition, EventTrigger, ExrailProgram, IfCondition, Inst,
};
use crate::codegen::exrail::RouteId;
use crate::codegen::exrail::SequenceId;
use crate::codegen::exrail::SignalId;
use crate::codegen::exrail::SpeedValue;
use crate::codegen::exrail::TurnoutId;
use crate::codegen::exrail::VPin;
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Maximum virtual pin value.
const VPIN_MAX: u16 = 32767;

/// Maximum DCC speed value (0-127).
const SPEED_MAX: u8 = 127;

/// Maximum allowable CALL nesting depth.
const MAX_CALL_DEPTH: usize = 5;

/// Estimated bytecode size limit.
const MAX_BYTECODE_SIZE: usize = 8192;

/// Estimated bytes per instruction.
const BYTES_PER_INST: usize = 3;

/// Maximum number of instructions allowed across the whole program.
const MAX_INSTRUCTIONS: usize = MAX_BYTECODE_SIZE / BYTES_PER_INST;

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Errors produced by the EXRAIL verifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    // --- Reference errors ---
    /// A referenced sequence does not exist.
    UndefinedSequence(SequenceId),
    /// A referenced turnout does not exist.
    UndefinedTurnout(TurnoutId),
    /// A referenced signal does not exist.
    UndefinedSignal(SignalId),
    /// A referenced route does not exist.
    UndefinedRoute(RouteId),

    // --- Duplicate errors ---
    /// Two sequences share the same ID.
    DuplicateSequence(SequenceId),
    /// Two turnout definitions share the same ID.
    DuplicateTurnout(TurnoutId),
    /// Two signal definitions share the same ID.
    DuplicateSignal(SignalId),

    // --- Operand range errors ---
    /// A virtual pin value exceeds the allowed range.
    VpinOutOfRange(VPin, u16, u16),
    /// A speed value exceeds 0-127.
    SpeedOutOfRange(SpeedValue, u8, u8),

    // --- Structural errors ---
    /// Instructions exist after a `Return` in a sequence.
    DeadCodeAfterReturn,
    /// A sequence has no instructions.
    EmptySequence(SequenceId),

    // --- CALL / RETURN errors ---
    /// Maximum call depth exceeded.
    CallStackOverflow(usize),
    /// A `Return` instruction with no matching `Call`.
    ReturnWithoutCall,

    // --- Event errors ---
    /// An event trigger contains an unrecognised identifier.
    InvalidEventTrigger(String),

    // --- Program errors ---
    /// Total program size exceeds the bytecode limit.
    ProgramTooBig(usize, usize),
}

// ---------------------------------------------------------------------------
// Verifier struct
// ---------------------------------------------------------------------------

/// EXRAIL semantic verifier.
///
/// Holds verification state (entity sets, error accumulator) so that
/// verification passes mutate `self` rather than threading independent
/// accumulators through every helper.
#[derive(Debug, Clone)]
pub struct ExrailVerify {
    /// Accumulated errors found during verification.
    errors: Vec<VerifyError>,
    /// All defined sequence IDs (collected in pass 1).
    defined_sequences: HashSet<u32>,
    /// All defined turnout IDs (collected in pass 1).
    defined_turnouts: HashSet<u32>,
    /// All defined signal IDs (collected in pass 1).
    defined_signals: HashSet<u32>,
    /// All defined route IDs (collected in pass 1).
    defined_routes: HashSet<u32>,
    /// Sequence-ID → sequence reference for CALL depth tracking.
    _seq_map: HashMap<u32, u32>,
}

impl Default for ExrailVerify {
    fn default() -> Self {
        Self::new()
    }
}

impl ExrailVerify {
    /// Create a new verifier with empty state.
    #[must_use]
    pub fn new() -> Self {
        ExrailVerify {
            errors: Vec::new(),
            defined_sequences: HashSet::new(),
            defined_turnouts: HashSet::new(),
            defined_signals: HashSet::new(),
            defined_routes: HashSet::new(),
            _seq_map: HashMap::new(),
        }
    }

    /// Run all verification passes on `program` and return any errors found.
    ///
    /// After calling `verify`, the verifier's state can be inspected or
    /// reused via `self`.
    #[must_use]
    pub fn verify(&mut self, program: &ExrailProgram) -> Vec<VerifyError> {
        self.errors.clear();
        self.collect_definitions(program);
        self.walk_sequences(program);
        self.walk_event_handlers(program);
        self.check_program_size(program);
        std::mem::take(&mut self.errors)
    }

    // ── Pass 1: Entity collection ────────────────────────────────────────

    /// Collect all defined entity IDs from the program, detecting duplicates.
    fn collect_definitions(&mut self, program: &ExrailProgram) {
        self.defined_sequences.clear();
        self.defined_turnouts.clear();
        self.defined_signals.clear();
        self.defined_routes.clear();

        // Sequences
        for seq in &program.sequences {
            if !self.defined_sequences.insert(seq.id.0) {
                self.errors
                    .push(VerifyError::DuplicateSequence(seq.id));
            }
        }

        // Turnouts
        for def in &program.definitions {
            if let Some(id) = Self::turnout_id(def)
                && !self.defined_turnouts.insert(id)
            {
                self.errors
                    .push(VerifyError::DuplicateTurnout(TurnoutId(id)));
            }
        }

        // Signals
        for def in &program.definitions {
            if let Some(id) = Self::signal_id(def)
                && !self.defined_signals.insert(id)
            {
                self.errors
                    .push(VerifyError::DuplicateSignal(SignalId(id)));
            }
        }

        // Routes
        for def in &program.definitions {
            if let Definition::Route { id, .. } = def {
                self.defined_routes.insert(id.0);
            }
        }
    }

    /// Extract the turnout ID from a definition if it is a turnout variant.
    fn turnout_id(def: &Definition) -> Option<u32> {
        match def {
            Definition::Turnout { id, .. }
            | Definition::ServoTurnout { id, .. }
            | Definition::PinTurnout { id, .. } => Some(id.0),
            _ => None,
        }
    }

    /// Extract the signal ID from a definition if it is a signal variant.
    fn signal_id(def: &Definition) -> Option<u32> {
        match def {
            Definition::Signal { id, .. }
            | Definition::SignalH { id, .. }
            | Definition::DccSignal { id, .. }
            | Definition::ServoSignal { id, .. } => Some(id.0),
            _ => None,
        }
    }

    // ── Pass 2: Sequence walking ─────────────────────────────────────────

    /// Walk all sequences in the program.
    fn walk_sequences(&mut self, program: &ExrailProgram) {
        for seq in &program.sequences {
            if seq.body.is_empty() {
                self.errors.push(VerifyError::EmptySequence(seq.id));
                continue;
            }
            self.walk_body(&seq.body, 1, program);
        }
    }

    /// Walk a flat slice of instructions, checking references, operand
    /// ranges, call depth, and dead-code-after-return.
    fn walk_body(&mut self, body: &[Inst], depth: usize, program: &ExrailProgram) {
        let mut seen_return = false;

        for inst in body {
            if seen_return {
                self.errors.push(VerifyError::DeadCodeAfterReturn);
                break;
            }

            match inst {
                // ── Turnout ──────────────────────────────────────────────
                Inst::Throw(id) | Inst::Close(id) | Inst::ToggleTurnout(id) => {
                    self.check_turnout(id.0);
                }

                // ── Loco (no entity checks in current scope) ─────────────
                Inst::Fwd(_)
                | Inst::Rev(_)
                | Inst::SpeedUp(_, _)
                | Inst::SlowDown(_, _)
                | Inst::SpeedRel(_, _)
                | Inst::Momentum(_, _)
                | Inst::InvertDirection(_)
                | Inst::Forget(_)
                | Inst::Consist { .. }
                | Inst::Fon { .. }
                | Inst::Foff { .. }
                | Inst::Ftoggle { .. }
                | Inst::EstopAll
                | Inst::DccActivate(_)
                | Inst::Delay(_)
                | Inst::DelayMins(_)
                | Inst::DelayMs(_)
                | Inst::RandWait(_, _)
                | Inst::EndTask
                | Inst::KillAll
                | Inst::Pause
                | Inst::Resume
                | Inst::PowerOn
                | Inst::PowerOff => {}

                // ── Speed ────────────────────────────────────────────────
                Inst::Speed(_, speed) => {
                    self.check_speed_range(*speed);
                }

                // ── Signal ───────────────────────────────────────────────
                Inst::Red(id)
                | Inst::Green(id)
                | Inst::Amber(id)
                | Inst::Drive(id)
                | Inst::WaitWhileRed(id)
                | Inst::Aspect(id, _) => {
                    self.check_signal(id.0);
                }

                // ── Output / Sensor wait (VPin range) ────────────────────
                Inst::Set(pin)
                | Inst::Reset(pin)
                | Inst::Blink(pin)
                | Inst::Servo { pin, .. }
                | Inst::At(pin)
                | Inst::After(pin, _)
                | Inst::AtGte { pin, .. }
                | Inst::AtLt { pin, .. } => {
                    self.check_vpin_range(*pin);
                }

                // ── Block-structured conditional ─────────────────────────
                Inst::If {
                    cond,
                    then_body,
                    else_body,
                } => {
                    self.check_if_condition(cond);
                    self.walk_body(then_body, depth, program);
                    self.walk_body(else_body, depth, program);
                }

                // ── Subroutine ───────────────────────────────────────────
                Inst::Call(id) => {
                    self.check_sequence(id.0);
                    if depth >= MAX_CALL_DEPTH {
                        self.errors
                            .push(VerifyError::CallStackOverflow(depth));
                    } else {
                        let target_seq = program.sequences.iter().find(|s| s.id.0 == id.0);
                        if let Some(seq) = target_seq {
                            self.walk_body(&seq.body, depth + 1, program);
                        }
                    }
                }
                Inst::Return => {
                    if depth <= 1 {
                        self.errors.push(VerifyError::ReturnWithoutCall);
                    }
                    seen_return = true;
                }

                // ── Follow / Task start (sequence refs) ──────────────────
                Inst::Follow(id) | Inst::Start(id) => {
                    self.check_sequence(id.0);
                }
            }
        }
    }

    // ── Reference checkers ───────────────────────────────────────────────

    fn check_sequence(&mut self, id: u32) {
        if !self.defined_sequences.contains(&id) {
            self.errors
                .push(VerifyError::UndefinedSequence(SequenceId(id)));
        }
    }

    fn check_turnout(&mut self, id: u32) {
        if !self.defined_turnouts.contains(&id) {
            self.errors
                .push(VerifyError::UndefinedTurnout(TurnoutId(id)));
        }
    }

    fn check_signal(&mut self, id: u32) {
        if !self.defined_signals.contains(&id) {
            self.errors
                .push(VerifyError::UndefinedSignal(SignalId(id)));
        }
    }

    // ── Operand range checkers ───────────────────────────────────────────

    fn check_vpin_range(&mut self, pin: VPin) {
        if pin.0 > VPIN_MAX {
            self.errors
                .push(VerifyError::VpinOutOfRange(pin, 0, VPIN_MAX));
        }
    }

    fn check_speed_range(&mut self, speed: SpeedValue) {
        if speed.0 > SPEED_MAX {
            self.errors
                .push(VerifyError::SpeedOutOfRange(speed, 0, SPEED_MAX));
        }
    }

    // ── Pass 3: Event handlers ───────────────────────────────────────────

    /// Walk all event handlers, validating handler sequence references
    /// and trigger entity references.
    fn walk_event_handlers(&mut self, program: &ExrailProgram) {
        for handler in &program.event_handlers {
            self.check_sequence(handler.handler.0);
            match &handler.trigger {
                EventTrigger::OnChange(pin)
                | EventTrigger::OnButton(pin)
                | EventTrigger::OnActivate(pin)
                | EventTrigger::OnDeactivate(pin) => {
                    self.check_vpin_range(*pin);
                }
                EventTrigger::OnClose(id)
                | EventTrigger::OnThrow(id)
                | EventTrigger::OnRed(id) => {
                    self.check_turnout(id.0);
                }
                EventTrigger::OnSensor(_)
                | EventTrigger::OnTime { .. }
                | EventTrigger::OnClockTime { .. }
                | EventTrigger::OnBitmap(_) => {}
            }
        }
    }

    // ── IfCondition checker ──────────────────────────────────────────────

    fn check_if_condition(&mut self, cond: &IfCondition) {
        match cond {
            IfCondition::Closed(id) | IfCondition::Thrown(id) => {
                self.check_turnout(id.0);
            }
            IfCondition::Red(id) | IfCondition::Green(id) | IfCondition::Amber(id) => {
                self.check_signal(id.0);
            }
            IfCondition::Active(pin)
            | IfCondition::NotActive(pin)
            | IfCondition::Reserved(pin)
            | IfCondition::Gte { pin, .. }
            | IfCondition::Lt { pin, .. } => {
                self.check_vpin_range(*pin);
            }
            IfCondition::Random(_) | IfCondition::Loco(_) | IfCondition::Timeout(_) => {}
            IfCondition::All(conds) | IfCondition::Any(conds) => {
                for c in conds {
                    self.check_if_condition(c);
                }
            }
        }
    }

    // ── Pass 4: Program size ─────────────────────────────────────────────

    /// Count all instructions in the program and check against the
    /// bytecode limit.
    fn check_program_size(&mut self, program: &ExrailProgram) {
        let total = Self::count_instructions(program);
        if total > MAX_INSTRUCTIONS {
            self.errors
                .push(VerifyError::ProgramTooBig(total, MAX_INSTRUCTIONS));
        }
    }

    fn count_instructions(program: &ExrailProgram) -> usize {
        let mut count = 0;
        for seq in &program.sequences {
            count += Self::count_body(&seq.body);
        }
        count
    }

    fn count_body(body: &[Inst]) -> usize {
        let mut count = 0;
        for inst in body {
            count += 1;
            if let Inst::If {
                then_body, else_body, ..
            } = inst
            {
                count += Self::count_body(then_body);
                count += Self::count_body(else_body);
            }
        }
        count
    }
}

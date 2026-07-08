//! Structural EXRAIL IR types.
//!
//! These types represent the high-level structure of an EXRAIL program:
//! definitions, sequences, event handlers, and instructions.

use super::{
    FunctionIdx, LocoId, RouteId, SensorId, SequenceId, SignalId, SignalKind, SpeedValue,
    TurnoutId, VPin,
};

// ---------------------------------------------------------------------------
// ExrailProgram
// ---------------------------------------------------------------------------

/// Top-level EXRAIL program.
#[derive(Debug, Clone)]
pub struct ExrailProgram {
    /// Track layout definitions (turnouts, signals, sensors, etc.).
    pub definitions: Vec<Definition>,
    /// Named instruction sequences.
    pub sequences: Vec<Sequence>,
    /// Event-triggered sequence dispatchers.
    pub event_handlers: Vec<EventHandler>,
}

// ---------------------------------------------------------------------------
// Definition
// ---------------------------------------------------------------------------

/// A track-layout definition.
#[derive(Debug, Clone)]
pub enum Definition {
    /// Standard turnout/solenoid.
    Turnout {
        id: TurnoutId,
        pin: VPin,
    },
    /// Standard signal.
    Signal {
        id: SignalId,
        kind: SignalKind,
        pin: VPin,
    },
    /// Servo-controlled turnout.
    ServoTurnout {
        id: TurnoutId,
        pin: VPin,
    },
    /// Pin-based turnout.
    PinTurnout {
        id: TurnoutId,
        pin: VPin,
    },
    /// Signal-H type signal.
    SignalH {
        id: SignalId,
        pin: VPin,
    },
    /// DCC-controlled signal.
    DccSignal {
        id: SignalId,
        address: u16,
        subaddr: u8,
    },
    /// Servo-controlled signal.
    ServoSignal {
        id: SignalId,
        pin: VPin,
    },
    /// Route.
    Route {
        id: RouteId,
        pin: VPin,
    },
    /// Locomotive roster entry.
    Roster {
        id: LocoId,
        address: u16,
    },
    /// Automation sequence binding.
    Automation {
        id: SequenceId,
    },
}

// ---------------------------------------------------------------------------
// Sequence
// ---------------------------------------------------------------------------

/// A named sequence of EXRAIL instructions.
#[derive(Debug, Clone)]
pub struct Sequence {
    /// Unique identifier for this sequence.
    pub id: SequenceId,
    /// Optional human-readable name.
    pub name: Option<String>,
    /// The instruction body.
    pub body: Vec<Inst>,
}

// ---------------------------------------------------------------------------
// EventHandler / EventTrigger
// ---------------------------------------------------------------------------

/// An event-triggered handler that dispatches to a sequence.
#[derive(Debug, Clone)]
pub struct EventHandler {
    /// The trigger condition.
    pub trigger: EventTrigger,
    /// The sequence to run when triggered.
    pub handler: SequenceId,
}

/// The condition that triggers an event handler.
#[derive(Debug, Clone)]
pub enum EventTrigger {
    /// Fires when the virtual pin changes state.
    OnChange(VPin),
    /// Fires when a pushbutton on the pin is pressed.
    OnButton(VPin),
    /// Fires when the turnout is closed.
    OnClose(TurnoutId),
    /// Fires when the turnout is thrown.
    OnThrow(TurnoutId),
    /// Fires when the pin is activated.
    OnActivate(VPin),
    /// Fires when the pin is deactivated.
    OnDeactivate(VPin),
    /// Fires when the signal shows red.
    OnRed(TurnoutId),
    /// Fires at a specific wall-clock time each day.
    OnTime {
        hours: u8,
        minutes: u8,
    },
    /// Fires at a specific clock time in minutes.
    OnClockTime {
        minutes: u16,
    },
    /// Fires when a sensor is triggered.
    OnSensor(SensorId),
    /// Fires on a bitmap value.
    OnBitmap(u8),
}

// ---------------------------------------------------------------------------
// Inst
// ---------------------------------------------------------------------------

/// An EXRAIL instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Inst {
    // --- Turnout ---
    /// Throw (activate) a turnout.
    Throw(TurnoutId),
    /// Close (deactivate) a turnout.
    Close(TurnoutId),
    /// Toggle a turnout between thrown and closed.
    ToggleTurnout(TurnoutId),

    // --- Loco ---
    /// Set locomotive direction to forward.
    Fwd(LocoId),
    /// Set locomotive direction to reverse.
    Rev(LocoId),
    /// Set locomotive speed (0-127).
    Speed(LocoId, SpeedValue),
    /// Increase speed by a step count.
    SpeedUp(LocoId, u8),
    /// Decrease speed by a step count.
    SlowDown(LocoId, u8),
    /// Adjust speed by a signed relative amount.
    SpeedRel(LocoId, i8),
    /// Set momentum (inertia) value.
    Momentum(LocoId, u8),
    /// Invert locomotive direction.
    InvertDirection(LocoId),
    /// Emergency stop all locomotives.
    EstopAll,
    /// Remove a locomotive from the command station's tracking.
    Forget(LocoId),
    /// Create a consist (lead + trail).
    Consist {
        lead: LocoId,
        trail: LocoId,
    },

    // --- Function ---
    /// Turn a locomotive function on.
    Fon {
        loco: LocoId,
        func: FunctionIdx,
    },
    /// Turn a locomotive function off.
    Foff {
        loco: LocoId,
        func: FunctionIdx,
    },
    /// Toggle a locomotive function.
    Ftoggle {
        loco: LocoId,
        func: FunctionIdx,
    },

    // --- Signal ---
    /// Set signal to red.
    Red(SignalId),
    /// Set signal to green.
    Green(SignalId),
    /// Set signal to amber.
    Amber(SignalId),
    /// Drive signal aspect.
    Drive(SignalId),
    /// Wait until signal shows red.
    WaitWhileRed(SignalId),
    /// Set signal to a specific aspect value.
    Aspect(SignalId, u8),
    /// Activate DCC accessory decoder at address.
    DccActivate(u16),

    // --- Output ---
    /// Set (turn on) a virtual pin output.
    Set(VPin),
    /// Reset (turn off) a virtual pin output.
    Reset(VPin),
    /// Blink a virtual pin output.
    Blink(VPin),
    /// Set a servo position.
    Servo {
        pin: VPin,
        position: u8,
        profile: u8,
        duration: u16,
    },

    // --- Sensor Wait ---
    /// Wait until a virtual pin is active.
    At(VPin),
    /// Wait until a virtual pin is >= threshold.
    AtGte {
        pin: VPin,
        threshold: u16,
    },
    /// Wait until a virtual pin is < threshold.
    AtLt {
        pin: VPin,
        threshold: u16,
    },
    /// Wait for pin to activate, with optional timeout.
    After(VPin, Option<u16>),

    // --- Timing ---
    /// Delay in seconds.
    Delay(u32),
    /// Delay in minutes.
    DelayMins(u16),
    /// Delay in milliseconds.
    DelayMs(u32),
    /// Random delay between min and max seconds.
    RandWait(u16, u16),

    // --- Block-structured control flow ---
    /// Conditional branch.
    If {
        cond: IfCondition,
        then_body: Box<[Inst]>,
        else_body: Box<[Inst]>,
    },

    // --- Subroutine ---
    /// Call a sequence as a subroutine.
    Call(SequenceId),
    /// Return from a subroutine.
    Return,
    /// Follow (jump to) a sequence.
    Follow(SequenceId),

    // --- Task ---
    /// Start a sequence as a concurrent task.
    Start(SequenceId),
    /// End the current task.
    EndTask,
    /// Kill all running tasks.
    KillAll,
    /// Pause the current task.
    Pause,
    /// Resume a paused task.
    Resume,

    // --- Power ---
    /// Turn layout power on.
    PowerOn,
    /// Turn layout power off.
    PowerOff,
}

// ---------------------------------------------------------------------------
// IfCondition
// ---------------------------------------------------------------------------

/// A condition used in the `Inst::If` instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum IfCondition {
    /// True when the virtual pin is active.
    Active(VPin),
    /// True when the virtual pin is not active.
    NotActive(VPin),
    /// True when the turnout is closed.
    Closed(TurnoutId),
    /// True when the turnout is thrown.
    Thrown(TurnoutId),
    /// True when the signal shows red.
    Red(SignalId),
    /// True when the signal shows green.
    Green(SignalId),
    /// True when the signal shows amber.
    Amber(SignalId),
    /// True when the pin value >= threshold.
    Gte {
        pin: VPin,
        value: u16,
    },
    /// True when the pin value < threshold.
    Lt {
        pin: VPin,
        value: u16,
    },
    /// Random chance (0-100 percent).
    Random(u8),
    /// True when the virtual pin is reserved.
    Reserved(VPin),
    /// True when the locomotive is detected.
    Loco(LocoId),
    /// True after a timeout in seconds.
    Timeout(u32),
    /// All conditions must be true (AND).
    All(Vec<IfCondition>),
    /// Any condition must be true (OR).
    Any(Vec<IfCondition>),
}

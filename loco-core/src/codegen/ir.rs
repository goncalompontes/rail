//! EXRAIL language AST — fully typed representation of an EXRAIL program.
//!
//! Every EXRAIL construct maps to exactly one AST node. The type system
//! prevents constructing invalid EXRAIL programs: you can't pass a
//! signal_id to a turnout command, or forget a required parameter.
//!
//! All constrained values use the newtype wrappers from `types.rs` which
//! enforce their documented EXRAIL ranges at construction time.

use std::io::Write;

use super::types::*;

// ── Top-level program ─────────────────────────────────────

/// A fully typed EXRAIL program ready for C++ rendering.
///
/// Contains a sequence of [`ExrailItem`] entries — definitions,
/// sequences, event handlers, and HAL declarations — that represent
/// the entire compiled model railroad automation. The type system
/// guarantees that all references (pin IDs, sequence IDs, loco IDs)
/// are internally consistent.
#[derive(Debug, Clone)]
pub struct ExrailProgram {
    pub items: Vec<ExrailItem>,
}

/// A top-level item in an EXRAIL program.
///
/// Each variant corresponds to a section of the generated C++ header:
/// hardware definitions (turnouts, signals, sensors, etc.), executable
/// sequences (procedures, routes, automations), event handlers that
/// trigger sequences on hardware state changes, and HAL board
/// declarations that describe the physical I/O layout.
#[derive(Debug, Clone)]
pub enum ExrailItem {
    Definition(ExrailDefinition),
    Sequence(ExrailSequence),
    EventHandler {
        trigger: EventTrigger,
        block: ExrailBlock,
    },
    Hal(HalDeclaration),
    HalIgnoreDefaults,
}

/// A HAL board declaration — one `HAL(driver, firstVpin, numPins, i2cAddress)`
/// line, matching the real per-driver arg shape common I2C expander drivers
/// (`MCP23017`/`PCF8574`/`Servo_PCA9685`) use.
#[derive(Debug, Clone)]
pub struct HalDeclaration {
    /// The literal HAL macro identifier, e.g. `"MCP23017"`.
    pub driver_macro: String,
    pub first_vpin: u16,
    pub num_pins: u8,
    pub i2c_address: u8,
}

// ── Servo profile ─────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServoProfile {
    Instant,
    Fast,
    Medium,
    Slow,
    Bounce,
}

// ── Definitions ───────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum ExrailDefinition {
    Turnout {
        id: TurnoutId,
        addr: DccAddress,
        subaddr: DccSubaddr,
        description: Option<String>,
    },
    PinTurnout {
        id: TurnoutId,
        vpin: VPin,
        description: Option<String>,
    },
    ServoTurnout {
        id: TurnoutId,
        vpin: VPin,
        active: ServoAngle,
        inactive: ServoAngle,
        profile: ServoProfile,
        description: Option<String>,
    },
    VirtualTurnout {
        id: TurnoutId,
        description: Option<String>,
    },
    /// `SIGNAL(red, amber, green)` — three VPINs, no such thing as a
    /// single-pin signal in real EXRAIL.
    Signal {
        id: SignalId,
        red: VPin,
        amber: VPin,
        green: VPin,
    },
    DccSignal {
        id: SignalId,
        addr: DccAddress,
        subaddr: DccSubaddr,
    },
    ServoSignal {
        id: SignalId,
        vpin: VPin,
        red: ServoAngle,
        amber: ServoAngle,
        green: ServoAngle,
    },
    Sensor {
        id: SensorId,
        vpin: VPin,
    },
    /// `ROSTER(loco_id, name, functions)` — two strings, no numeric
    /// address (the `id` itself is the DCC address, same as everywhere
    /// else a loco is referenced). `functions` is a DCC-EX function-label
    /// definition string (e.g. "Headlight/Bell*/Horn") — Rail has no
    /// syntax to specify this yet, so it's always empty for now.
    Roster {
        id: LocoId,
        name: String,
        functions: String,
    },
    DccTurntable {
        id: TurntableId,
        home_angle: u64,
        description: Option<String>,
    },
    ExtTurntable {
        id: TurntableId,
        vpin: VPin,
        home_angle: u64,
        description: Option<String>,
    },
    AddTurntablePosition {
        id: TurntableId,
        position_id: u64,
        value: u64,
        angle: u64,
        description: Option<String>,
    },
}

// ── Sequences ─────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum ExrailSequence {
    Sequence {
        id: SequenceId,
        block: ExrailBlock,
    },
    Route {
        id: SequenceId,
        description: Option<String>,
        block: ExrailBlock,
    },
    Automation {
        id: SequenceId,
        description: Option<String>,
        block: ExrailBlock,
    },
}

// ── Block (linear instruction sequence with control flow) ─

#[derive(Debug, Clone)]
pub struct ExrailBlock {
    pub stmts: Vec<ExrailStmt>,
}

// ── Main statement enum ──────────────────────────────────

#[derive(Debug, Clone)]
pub enum ExrailStmt {
    Turnout(TurnoutCommand),
    Signal(SignalCommand),
    Loco(LocoCommand),
    ExplicitLoco(ExplicitLocoCommand),
    Function(FunctionCommand),
    RemoteLoco(RemoteLocoCommand),
    Pin(PinCommand),
    Timing(TimingCommand),
    Wait(WaitCommand),
    ControlFlow(ControlFlowCommand),
    TrackPower(TrackPowerCommand),
    BlockManagement(BlockManagementCommand),
    Stash(StashCommand),
    Route(RouteCommand),
    Consist(ConsistCommand),
    Output(OutputCommand),
    Dcc(DccCommand),
    Sound(SoundCommand),
    Lcc(LccCommand),
    If {
        condition: IfCondition,
        then_block: ExrailBlock,
        else_block: ExrailBlock,
    },
}

// ── Turnout commands ─────────────────────────────────────

#[derive(Debug, Clone)]
pub enum TurnoutCommand {
    Throw { turnout_id: TurnoutId },
    Close { turnout_id: TurnoutId },
    Toggle { turnout_id: TurnoutId },
}

// ── Signal commands ──────────────────────────────────────

#[derive(Debug, Clone)]
pub enum SignalCommand {
    Red { signal_id: SignalId },
    Amber { signal_id: SignalId },
    Green { signal_id: SignalId },
    Drive { signal_id: SignalId },
    Aspect { signal_id: SignalId, value: u64 },
    WaitRed { signal_id: SignalId },
}

// ── Loco commands (implicit current loco) ────────────────

#[derive(Debug, Clone)]
pub enum LocoCommand {
    Fwd { speed: Speed },
    Rev { speed: Speed },
    SetSpeed { speed: Speed },
    Stop,
    EStopAll,
    SpeedUp { steps: u64 },
    SlowDown { steps: u64 },
    SpeedRel { delta: i64 },
    Momentum { value: u64 },
    Invert,
    SaveSpeed,
    RestoreSpeed,
    Forget,
}

// ── Loco commands (explicit loco ID) ─────────────────────

#[derive(Debug, Clone)]
pub enum ExplicitLocoCommand {
    Fwd { loco_id: LocoId, speed: Speed },
    Rev { loco_id: LocoId, speed: Speed },
    SetSpeed { loco_id: LocoId, speed: Speed },
    Stop { loco_id: LocoId },
    EStop { loco_id: LocoId },
    SetLoco { loco_id: LocoId },
    SpeedUp { loco_id: LocoId, steps: u64 },
    SlowDown { loco_id: LocoId, steps: u64 },
    SpeedRel { loco_id: LocoId, delta: i64 },
    Momentum { loco_id: LocoId, value: u64 },
    Invert { loco_id: LocoId },
    SaveSpeed { loco_id: LocoId },
    RestoreSpeed { loco_id: LocoId },
    Forget { loco_id: LocoId },
}

// ── Loco function commands ───────────────────────────────

#[derive(Debug, Clone)]
pub enum FunctionCommand {
    On { func: FuncIdx },
    Off { func: FuncIdx },
    Toggle { func: FuncIdx },
}

// ── Remote loco commands (cab control) ───────────────────

#[derive(Debug, Clone)]
pub enum RemoteLocoCommand {
    Fwd { loco_id: LocoId, speed: Speed },
    Rev { loco_id: LocoId, speed: Speed },
    Fon { loco_id: LocoId, func: FuncIdx },
    Foff { loco_id: LocoId, func: FuncIdx },
    Ftoggle { loco_id: LocoId, func: FuncIdx },
    SaveSpeed { loco_id: LocoId },
    RestoreSpeed { loco_id: LocoId },
}

// ── Pin / I/O commands ───────────────────────────────────

#[derive(Debug, Clone)]
pub enum PinCommand {
    Set {
        vpin: VPin,
    },
    Reset {
        vpin: VPin,
    },
    Blink {
        vpin: VPin,
        on_ms: DelayMs,
        off_ms: DelayMs,
    },
    Fade {
        vpin: VPin,
        value: u64,
        ms: DelayMs,
    },
    Servo {
        vpin: VPin,
        position: ServoAngle,
        profile: ServoProfile,
        duration: DelayMs,
    },
    Latch {
        vpin: VPin,
    },
    Unlatch {
        vpin: VPin,
    },
}

// ── Timing commands ──────────────────────────────────────

#[derive(Debug, Clone)]
pub enum TimingCommand {
    Delay { ms: DelayMs },
    DelayMins { mins: u64 },
    DelayMs { ms: DelayMs },
    RandWait { min_ms: DelayMs, max_ms: DelayMs },
}

// ── Blocking wait commands ───────────────────────────────

#[derive(Debug, Clone)]
pub enum WaitCommand {
    At {
        vpin: VPin,
    },
    After {
        vpin: VPin,
        debounce_ms: Option<DelayMs>,
    },
    AtGte {
        vpin: VPin,
        value: u64,
    },
    AtLt {
        vpin: VPin,
        value: u64,
    },
    AtTimeout {
        vpin: VPin,
        timeout_ms: DelayMs,
    },
    WaitRed {
        signal_id: SignalId,
    },
    // No WaitAmber/WaitGreen — EXRAIL has no blocking wait for amber/green,
    // only WAIT_WHILE_RED.
    WaitForTt {
        turntable_id: TurntableId,
    },
}

// ── Control flow commands ────────────────────────────────

#[derive(Debug, Clone)]
pub enum ControlFlowCommand {
    Call {
        sequence_id: SequenceId,
    },
    Return,
    Follow {
        sequence_id: SequenceId,
    },
    Start {
        sequence_id: SequenceId,
    },
    /// `START_SHARED(seq_id)` — new task sharing the current task's loco.
    StartShared {
        sequence_id: SequenceId,
    },
    /// `SENDLOCO(cab, seq_id)` — new task bound to an explicit cab address.
    SendLoco {
        loco_id: LocoId,
        sequence_id: SequenceId,
    },
    EndTask,
    Pause,
    Resume,
    KillAll,
}

// ── Track power commands ─────────────────────────────────

#[derive(Debug, Clone)]
pub enum TrackPowerCommand {
    PowerOn,
    PowerOff,
}

// ── Block management commands ────────────────────────────

#[derive(Debug, Clone)]
pub enum BlockManagementCommand {
    Reserve { block_id: BlockId },
    Free { block_id: BlockId },
    FreeAll,
}

// ── Stash commands ───────────────────────────────────────

#[derive(Debug, Clone)]
pub enum StashCommand {
    Stash { stash_id: StashId },
    PickupStash { stash_id: StashId },
    ClearStash { stash_id: StashId },
    ClearAllStash,
    ClearAnyStash,
}

// ── Route state management commands ──────────────────────

#[derive(Debug, Clone)]
pub enum RouteCommand {
    SetActive { route_id: RouteId },
    SetInactive { route_id: RouteId },
    SetHidden { route_id: RouteId },
    SetDisabled { route_id: RouteId },
    SetCaption { route_id: RouteId, caption: String },
}

// ── Consist commands ─────────────────────────────────────

#[derive(Debug, Clone)]
pub enum ConsistCommand {
    /// `BUILD_CONSIST(loco_id)` — real EXRAIL takes a single loco, not a
    /// lead/trail pair; there's no "trailing loco" concept in the macro.
    Build {
        loco_id: LocoId,
    },
    Break,
}

// ── Output / display commands ────────────────────────────

#[derive(Debug, Clone)]
pub enum OutputCommand {
    Print {
        text: String,
    },
    Serial {
        text: String,
    },
    Broadcast {
        text: String,
    },
    WithThrottle {
        text: String,
    },
    Lcd {
        row: u64,
        text: String,
    },
    Screen {
        display: u64,
        row: u64,
        text: String,
    },
    Message {
        text: String,
    },
    Parse {
        text: String,
    },
}

// ── DCC commands ────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum DccCommand {
    Activate {
        address: DccAddress,
        subaddr: DccSubaddr,
    },
    ReadLoco,
    Join,
    Unjoin,
    /// `POM(cv, value)` — operates on the currently-`SETLOCO`'d loco;
    /// there's no per-cab form (that would be `XPOM`, not currently
    /// modeled — no Rail syntax constructs this yet).
    Pom {
        cv: u64,
        value: u64,
    },
}

// ── Sound commands ──────────────────────────────────────

#[derive(Debug, Clone)]
pub enum SoundCommand {
    PlayTrack { vpin: VPin, track: u64, volume: u64 },
    PlayRepeat { vpin: VPin, track: u64, volume: u64 },
    PlayStop { vpin: VPin },
    PlayPause { vpin: VPin },
    PlayResume { vpin: VPin },
    PlayReset { vpin: VPin },
    PlayVolume { vpin: VPin, volume: u64 },
    PlayEq { vpin: VPin, eq: String },
    PlayFolder { vpin: VPin, folder: u64 },
}

// ── LCC commands ────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum LccCommand {
    Send { event_id: u64 },
    SendWithSender { sender_id: u64, event_id: u64 },
    AccOn { event_id: u64 },
    AccOff { event_id: u64 },
}

// ── If conditions ────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum IfCondition {
    Active {
        vpin: VPin,
    },
    NotActive {
        vpin: VPin,
    },
    Closed {
        turnout_id: TurnoutId,
    },
    Thrown {
        turnout_id: TurnoutId,
    },
    Red {
        signal_id: SignalId,
    },
    Amber {
        signal_id: SignalId,
    },
    Green {
        signal_id: SignalId,
    },
    Gte {
        vpin: VPin,
        value: u64,
    },
    Lt {
        vpin: VPin,
        value: u64,
    },
    Random {
        percent: RandomPct,
    },
    Timeout,
    Reserved {
        block_id: BlockId,
    },
    Loco {
        loco_id: LocoId,
    },
    Stash {
        stash_id: StashId,
    },
    StashedHere {
        stash_id: StashId,
    },
    BitmapAll {
        vpin: VPin,
        mask: u64,
    },
    BitmapAny {
        vpin: VPin,
        mask: u64,
    },
    RouteActive {
        route_id: RouteId,
    },
    RouteInactive {
        route_id: RouteId,
    },
    RouteHidden {
        route_id: RouteId,
    },
    RouteDisabled {
        route_id: RouteId,
    },
    TtPosition {
        turntable_id: TurntableId,
        position: u64,
    },
    /// `IF_ALL(vpin, vpin, ...)` — a flat VPIN list; EXRAIL has no way to
    /// mix heterogeneous sub-conditions (ACTIVE/CLOSED/RED/etc.) in one
    /// IF_ALL/IF_ANY.
    All {
        vpins: Vec<VPin>,
    },
    Any {
        vpins: Vec<VPin>,
    },
}

// ── Event triggers ───────────────────────────────────────

#[derive(Debug, Clone)]
pub enum EventTrigger {
    OnChange {
        vpin: VPin,
    },
    OnButton {
        vpin: VPin,
    },
    OnClose {
        turnout_id: TurnoutId,
    },
    OnThrow {
        turnout_id: TurnoutId,
    },
    OnRed {
        signal_id: SignalId,
    },
    OnAmber {
        signal_id: SignalId,
    },
    OnGreen {
        signal_id: SignalId,
    },
    OnSensor {
        vpin: VPin,
    },
    OnActivate {
        addr: DccAddress,
        subaddr: DccSubaddr,
    },
    OnDeactivate {
        addr: DccAddress,
        subaddr: DccSubaddr,
    },
    /// `ONTIME(minute_of_day)` — one arg.
    OnTime {
        minute_of_day: u16,
    },
    /// `ONCLOCKTIME(hours, minutes)` — two args.
    OnClockTime {
        hours: u8,
        minutes: u8,
    },
    OnClockMins {
        minutes: u64,
    },
    OnBitmap {
        vpin: VPin,
    },
    OnBlockEnter {
        block_id: BlockId,
    },
    OnBlockExit {
        block_id: BlockId,
    },
    OnRotate {
        turntable_id: TurntableId,
    },
    OnLcc {
        sender: u64,
        event: u64,
    },
    OnRailSyncOn,
    OnRailSyncOff,
    OnAccOn {
        event_id: u64,
    },
    OnAccOff {
        event_id: u64,
    },
    OnOverload {
        track_id: u64,
    },
}

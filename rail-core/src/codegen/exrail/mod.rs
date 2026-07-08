//! EXRAIL code generation.
//!
//! This module translates the compiled MIR into EXRAIL — the scripting language
//! used by DCC-EX `CommandStation` for model railroad automation.
//!
//! The module defines IR types for EXRAIL instructions, opcodes, and identifiers,
//! and provides a generator that walks the MIR and emits EXRAIL text output.

use std::fmt;

// ---------------------------------------------------------------------------
// Identifier newtypes
// ---------------------------------------------------------------------------

macro_rules! id_newtype_u32 {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $name(pub u32);

        impl From<u32> for $name {
            fn from(v: u32) -> Self {
                $name(v)
            }
        }
    };
}

id_newtype_u32!(SequenceId);
id_newtype_u32!(TurnoutId);
id_newtype_u32!(SignalId);
id_newtype_u32!(RouteId);
id_newtype_u32!(SensorId);
id_newtype_u32!(LocoId);

/// Virtual pin identifier (0-65535).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VPin(pub u16);

impl From<u16> for VPin {
    fn from(v: u16) -> Self {
        VPin(v)
    }
}

/// DCC speed value (0 = stop, 127 = max).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedValue(pub u8);

impl From<u8> for SpeedValue {
    fn from(v: u8) -> Self {
        SpeedValue(v)
    }
}

/// Locomotive function index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionIdx(pub u8);

impl From<u8> for FunctionIdx {
    fn from(v: u8) -> Self {
        FunctionIdx(v)
    }
}

/// Task identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskId(pub u8);

impl From<u8> for TaskId {
    fn from(v: u8) -> Self {
        TaskId(v)
    }
}

// ---------------------------------------------------------------------------
// SignalKind
// ---------------------------------------------------------------------------

/// The kind of signal head being defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalKind {
    /// Standard 3-aspect signal.
    Standard,
    /// Signal-H type.
    SignalH,
    /// DCC-controlled signal.
    Dcc,
    /// Servo-controlled signal.
    Servo,
    /// Virtual/internal signal.
    Virtual,
}

// ---------------------------------------------------------------------------
// Opcode
// ---------------------------------------------------------------------------

/// EXRAIL instruction opcodes.
///
/// Each variant maps to a DCC-EX EXRAIL command. The enum is `#[repr(u8)]`
/// so that opcodes can be serialised as single bytes in the IR.
///
/// All 256 u8 discriminants are valid — values 83–255 are reserved padding
/// variants whose debug output starts with `Reserved`, allowing the test
/// harness to count only the meaningful named opcodes.
#[allow(non_camel_case_types, missing_docs)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Opcode {
    // === Definition (0-6) ===
    Define = 0,
    Sequence = 1,
    Turnout = 2,
    Signal = 3,
    Sensor = 4,
    Loco = 5,
    Route = 6,

    // === Movement / Turnout (7-11) ===
    Throw = 7,
    Close = 8,
    Speed = 9,
    Fwd = 10,
    Rev = 11,

    // === Output Control (12-17) ===
    SetOutput = 12,
    ClearOutput = 13,
    PulseOutput = 14,
    SetAnalog = 15,
    ClearAnalog = 16,
    PulseAnalog = 17,

    // === Signal (18-23) ===
    Set = 18,
    Reset = 19,
    Red = 20,
    Green = 21,
    Yellow = 22,
    At = 23,

    // === Flow Control (24-35) ===
    Delay = 24,
    If = 25,
    Else = 26,
    EndIf = 27,
    Call = 28,
    Return = 29,
    Follow = 30,
    Goto = 31,
    Wait = 32,
    WaitSensor = 33,
    WaitTurnout = 34,
    WaitLoco = 35,

    // === Subroutine / Task (36-37) ===
    Start = 36,
    EndTask = 37,

    // === Event (38) ===
    OnChange = 38,

    // === Power (39-40) ===
    PowerOn = 39,
    PowerOff = 40,

    // === Loco / DCC (41-46) ===
    LocoSpeed = 41,
    LocoDir = 42,
    LocoFunction = 43,
    LocoOn = 44,
    LocoOff = 45,
    DccWave = 46,

    // === Sensor (47-48) ===
    SensorOn = 47,
    SensorOff = 48,

    // === Servo (49-50) ===
    ServoSet = 49,
    ServoTimer = 50,

    // === Analog (51-53) ===
    AnalogWrite = 51,
    ReadAnalog = 52,
    ReadSensor = 53,

    // === Notify / I/O (54-56) ===
    Notify = 54,
    Print = 55,
    Log = 56,

    // === Variable Operations (57-67) ===
    Variable = 57,
    Let = 58,
    Add = 59,
    Sub = 60,
    Mul = 61,
    Div = 62,
    And = 63,
    Or = 64,
    Xor = 65,
    Mod = 66,
    Not = 67,

    // === Comparison (68-73) ===
    Eq = 68,
    Neq = 69,
    Gt = 70,
    Lt = 71,
    Gte = 72,
    Lte = 73,

    // === File / System I/O (74-77) ===
    ReadFile = 74,
    WriteFile = 75,
    AppendFile = 76,
    DeleteFile = 77,

    // === Loop / Misc (78-81) ===
    Repeat = 78,
    Continue = 79,
    Break = 80,
    Halt = 81,

    // === End (82) ===
    EndExrail = 82,

    // === Reserved padding (83-255) ===
    Reserved83 = 83,
    Reserved84 = 84,
    Reserved85 = 85,
    Reserved86 = 86,
    Reserved87 = 87,
    Reserved88 = 88,
    Reserved89 = 89,
    Reserved90 = 90,
    Reserved91 = 91,
    Reserved92 = 92,
    Reserved93 = 93,
    Reserved94 = 94,
    Reserved95 = 95,
    Reserved96 = 96,
    Reserved97 = 97,
    Reserved98 = 98,
    Reserved99 = 99,
    Reserved100 = 100,
    Reserved101 = 101,
    Reserved102 = 102,
    Reserved103 = 103,
    Reserved104 = 104,
    Reserved105 = 105,
    Reserved106 = 106,
    Reserved107 = 107,
    Reserved108 = 108,
    Reserved109 = 109,
    Reserved110 = 110,
    Reserved111 = 111,
    Reserved112 = 112,
    Reserved113 = 113,
    Reserved114 = 114,
    Reserved115 = 115,
    Reserved116 = 116,
    Reserved117 = 117,
    Reserved118 = 118,
    Reserved119 = 119,
    Reserved120 = 120,
    Reserved121 = 121,
    Reserved122 = 122,
    Reserved123 = 123,
    Reserved124 = 124,
    Reserved125 = 125,
    Reserved126 = 126,
    Reserved127 = 127,
    Reserved128 = 128,
    Reserved129 = 129,
    Reserved130 = 130,
    Reserved131 = 131,
    Reserved132 = 132,
    Reserved133 = 133,
    Reserved134 = 134,
    Reserved135 = 135,
    Reserved136 = 136,
    Reserved137 = 137,
    Reserved138 = 138,
    Reserved139 = 139,
    Reserved140 = 140,
    Reserved141 = 141,
    Reserved142 = 142,
    Reserved143 = 143,
    Reserved144 = 144,
    Reserved145 = 145,
    Reserved146 = 146,
    Reserved147 = 147,
    Reserved148 = 148,
    Reserved149 = 149,
    Reserved150 = 150,
    Reserved151 = 151,
    Reserved152 = 152,
    Reserved153 = 153,
    Reserved154 = 154,
    Reserved155 = 155,
    Reserved156 = 156,
    Reserved157 = 157,
    Reserved158 = 158,
    Reserved159 = 159,
    Reserved160 = 160,
    Reserved161 = 161,
    Reserved162 = 162,
    Reserved163 = 163,
    Reserved164 = 164,
    Reserved165 = 165,
    Reserved166 = 166,
    Reserved167 = 167,
    Reserved168 = 168,
    Reserved169 = 169,
    Reserved170 = 170,
    Reserved171 = 171,
    Reserved172 = 172,
    Reserved173 = 173,
    Reserved174 = 174,
    Reserved175 = 175,
    Reserved176 = 176,
    Reserved177 = 177,
    Reserved178 = 178,
    Reserved179 = 179,
    Reserved180 = 180,
    Reserved181 = 181,
    Reserved182 = 182,
    Reserved183 = 183,
    Reserved184 = 184,
    Reserved185 = 185,
    Reserved186 = 186,
    Reserved187 = 187,
    Reserved188 = 188,
    Reserved189 = 189,
    Reserved190 = 190,
    Reserved191 = 191,
    Reserved192 = 192,
    Reserved193 = 193,
    Reserved194 = 194,
    Reserved195 = 195,
    Reserved196 = 196,
    Reserved197 = 197,
    Reserved198 = 198,
    Reserved199 = 199,
    Reserved200 = 200,
    Reserved201 = 201,
    Reserved202 = 202,
    Reserved203 = 203,
    Reserved204 = 204,
    Reserved205 = 205,
    Reserved206 = 206,
    Reserved207 = 207,
    Reserved208 = 208,
    Reserved209 = 209,
    Reserved210 = 210,
    Reserved211 = 211,
    Reserved212 = 212,
    Reserved213 = 213,
    Reserved214 = 214,
    Reserved215 = 215,
    Reserved216 = 216,
    Reserved217 = 217,
    Reserved218 = 218,
    Reserved219 = 219,
    Reserved220 = 220,
    Reserved221 = 221,
    Reserved222 = 222,
    Reserved223 = 223,
    Reserved224 = 224,
    Reserved225 = 225,
    Reserved226 = 226,
    Reserved227 = 227,
    Reserved228 = 228,
    Reserved229 = 229,
    Reserved230 = 230,
    Reserved231 = 231,
    Reserved232 = 232,
    Reserved233 = 233,
    Reserved234 = 234,
    Reserved235 = 235,
    Reserved236 = 236,
    Reserved237 = 237,
    Reserved238 = 238,
    Reserved239 = 239,
    Reserved240 = 240,
    Reserved241 = 241,
    Reserved242 = 242,
    Reserved243 = 243,
    Reserved244 = 244,
    Reserved245 = 245,
    Reserved246 = 246,
    Reserved247 = 247,
    Reserved248 = 248,
    Reserved249 = 249,
    Reserved250 = 250,
    Reserved251 = 251,
    Reserved252 = 252,
    Reserved253 = 253,
    Reserved254 = 254,
    Reserved255 = 255,
}

impl fmt::Display for Opcode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = format!("{self:?}");
        let mut result = String::with_capacity(name.len() + 4);
        for (i, ch) in name.chars().enumerate() {
            if ch.is_uppercase() && i > 0 {
                result.push('_');
            }
            result.push(ch.to_ascii_uppercase());
        }
        write!(f, "{result}")
    }
}

// ---------------------------------------------------------------------------
// EXRAIL IR types (definitions, sequences, event handlers, instructions)
// ---------------------------------------------------------------------------

/// Structural EXRAIL IR types.
///
/// Contains the high-level types that represent the structure of an EXRAIL
/// program: `ExrailProgram`, `Definition`, `Sequence`, `EventHandler`,
/// `EventTrigger`, `Inst`, and `IfCondition`.
pub mod ir;

/// EXRAIL C++ header renderer.
///
/// Contains the `render()` method on `ExrailProgram` that produces a
/// `myAutomation.h` C++ header file with EXRAIL definitions, sequences,
/// event handlers, and control flow structures.
pub mod render;

/// EXRAIL program verifier.
///
/// Validates an `ExrailProgram` for semantic correctness — reference
/// resolution, operand range checks, structural integrity, and size
/// limits — before code generation.
pub mod verify;

/// MIR→EXRAIL lowering pass.
///
/// Converts a [`MirProgram`] into an [`ExrailProgram`] by flattening CFGs,
/// extracting definitions from intrinsics, and mapping startup blocks.
pub mod lower;

#[cfg(test)]
mod tests;

//! Intrinsic operations in the Rail language.
//!
//! Intrinsics are built-in operations that map to EXRAIL commands on a
//! DCC-EX `CommandStation`. They form the leaf nodes of the execution graph.
//!
//! Each intrinsic has:
//! - A string identifier used in Rail source code
//! - An EXRAIL command name for codegen
//! - A notion of whether it has side effects
//! - A [`IntrinsicSig`] with typed params and return type

/// A primitive type that an intrinsic can accept or return.
///
/// These map directly to [`TyKind`](crate::semantic::type_builder::TyKind) values
/// but without the lifetime dependency on the type arena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveType {
    Int,
    Bool,
    Void,
}

/// The signature of an intrinsic: its parameter types and return type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntrinsicSig {
    /// Parameter types in declaration order.
    pub params: &'static [PrimitiveType],
    /// The return type.
    pub returns: PrimitiveType,
}

/// Built-in intrinsic operations in the Rail language.
///
/// These correspond directly to EXRAIL commands that control or query the
/// physical layout (e.g. pins, signals, turnouts, sensors, locomotives).
///
/// # Variants
///
/// | Variant | Rail name | EXRAIL | Side effects | Signature |
/// |---|---|---|---|---|
/// | `PinOn` | `pin_on` | SET | yes | `(Int) -> Void` |
/// | `PinOff` | `pin_off` | RESET | yes | `(Int) -> Void` |
/// | `Wait` | `wait` | DELAY | yes | `(Int) -> Void` |
/// | `SignalRed` | `signal_red` | RED | yes | `(Int) -> Void` |
/// | `SignalAmber` | `signal_amber` | AMBER | yes | `(Int) -> Void` |
/// | `SignalGreen` | `signal_green` | GREEN | yes | `(Int) -> Void` |
/// | `SignalIsRed` | `signal_is_red` | IFRED | no | `(Int) -> Bool` |
/// | `SignalIsAmber` | `signal_is_amber` | IFAMBER | no | `(Int) -> Bool` |
/// | `SignalIsGreen` | `signal_is_green` | IFGREEN | no | `(Int) -> Bool` |
/// | `TurnoutThrow` | `turnout_throw` | THROW | yes | `(Int) -> Void` |
/// | `TurnoutClose` | `turnout_close` | CLOSE | yes | `(Int) -> Void` |
/// | `TurnoutIsThrown` | `turnout_is_thrown` | IFTHROWN | no | `(Int) -> Bool` |
/// | `TurnoutIsClosed` | `turnout_is_closed` | IFCLOSED | no | `(Int) -> Bool` |
/// | `SensorActive` | `sensor_active` | IF | no | `(Int) -> Bool` |
/// | `SensorNotActive` | `sensor_not_active` | IFNOT | no | `(Int) -> Bool` |
/// | `LocoSpeed` | `loco_speed` | SPEED | yes | `(Int) -> Void` |
/// | `LocoFwd` | `loco_fwd` | FWD | yes | `(Int) -> Void` |
/// | `LocoRev` | `loco_rev` | REV | yes | `(Int) -> Void` |
/// | `LocoStop` | `loco_stop` | STOP | no | `() -> Void` |
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicKind {
    PinOn,
    PinOff,
    Wait,
    SignalRed,
    SignalAmber,
    SignalGreen,
    SignalIsRed,
    SignalIsAmber,
    SignalIsGreen,
    TurnoutThrow,
    TurnoutClose,
    TurnoutIsThrown,
    TurnoutIsClosed,
    SensorActive,
    SensorNotActive,
    LocoSpeed,
    LocoFwd,
    LocoRev,
    LocoStop,
}

impl IntrinsicKind {
    /// Returns the `IntrinsicKind` corresponding to the given string name.
    ///
    /// The name is the `snake_case` identifier used in Rail source code
    /// (e.g. `"pin_on"`, `"signal_red"`).
    ///
    /// Returns `None` if the name does not match any intrinsic.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "pin_on" => Some(Self::PinOn),
            "pin_off" => Some(Self::PinOff),
            "wait" => Some(Self::Wait),
            "signal_red" => Some(Self::SignalRed),
            "signal_amber" => Some(Self::SignalAmber),
            "signal_green" => Some(Self::SignalGreen),
            "signal_is_red" => Some(Self::SignalIsRed),
            "signal_is_amber" => Some(Self::SignalIsAmber),
            "signal_is_green" => Some(Self::SignalIsGreen),
            "turnout_throw" => Some(Self::TurnoutThrow),
            "turnout_close" => Some(Self::TurnoutClose),
            "turnout_is_thrown" => Some(Self::TurnoutIsThrown),
            "turnout_is_closed" => Some(Self::TurnoutIsClosed),
            "sensor_active" => Some(Self::SensorActive),
            "sensor_not_active" => Some(Self::SensorNotActive),
            "loco_speed" => Some(Self::LocoSpeed),
            "loco_fwd" => Some(Self::LocoFwd),
            "loco_rev" => Some(Self::LocoRev),
            "loco_stop" => Some(Self::LocoStop),
            _ => None,
        }
    }

    /// Returns the string identifier for this intrinsic, as used in Rail source code.
    ///
    /// This is the inverse of [`from_name`](Self::from_name).
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::PinOn => "pin_on",
            Self::PinOff => "pin_off",
            Self::Wait => "wait",
            Self::SignalRed => "signal_red",
            Self::SignalAmber => "signal_amber",
            Self::SignalGreen => "signal_green",
            Self::SignalIsRed => "signal_is_red",
            Self::SignalIsAmber => "signal_is_amber",
            Self::SignalIsGreen => "signal_is_green",
            Self::TurnoutThrow => "turnout_throw",
            Self::TurnoutClose => "turnout_close",
            Self::TurnoutIsThrown => "turnout_is_thrown",
            Self::TurnoutIsClosed => "turnout_is_closed",
            Self::SensorActive => "sensor_active",
            Self::SensorNotActive => "sensor_not_active",
            Self::LocoSpeed => "loco_speed",
            Self::LocoFwd => "loco_fwd",
            Self::LocoRev => "loco_rev",
            Self::LocoStop => "loco_stop",
        }
    }

    /// Whether this intrinsic has side effects on the physical layout.
    ///
    /// Command intrinsics (pin, signal, turnout control, loco control) have
    /// side effects. Query intrinsics (signal state, turnout state, sensor
    /// state) are pure reads.
    #[must_use]
    pub fn has_side_effects(&self) -> bool {
        matches!(
            self,
            Self::PinOn
                | Self::PinOff
                | Self::Wait
                | Self::SignalRed
                | Self::SignalAmber
                | Self::SignalGreen
                | Self::TurnoutThrow
                | Self::TurnoutClose
                | Self::LocoSpeed
                | Self::LocoFwd
                | Self::LocoRev
                | Self::LocoStop
        )
    }

    /// Returns the EXRAIL command name for this intrinsic.
    ///
    /// This is used during codegen to emit the correct EXRAIL instruction.
    #[must_use]
    pub fn exrail_command(&self) -> &'static str {
        match self {
            Self::PinOn => "SET",
            Self::PinOff => "RESET",
            Self::Wait => "DELAY",
            Self::SignalRed => "RED",
            Self::SignalAmber => "AMBER",
            Self::SignalGreen => "GREEN",
            Self::SignalIsRed => "IFRED",
            Self::SignalIsAmber => "IFAMBER",
            Self::SignalIsGreen => "IFGREEN",
            Self::TurnoutThrow => "THROW",
            Self::TurnoutClose => "CLOSE",
            Self::TurnoutIsThrown => "IFTHROWN",
            Self::TurnoutIsClosed => "IFCLOSED",
            Self::SensorActive => "IF",
            Self::SensorNotActive => "IFNOT",
            Self::LocoSpeed => "SPEED",
            Self::LocoFwd => "FWD",
            Self::LocoRev => "REV",
            Self::LocoStop => "STOP",
        }
    }

    /// Returns the full signature of this intrinsic: param types and return type.
    ///
    /// This is the single source of truth for the intrinsic's type information.
    /// Codegen and the type checker use this to validate calls and emit the
    /// correct EXRAIL command.
    #[must_use]
    pub fn signature(&self) -> &'static IntrinsicSig {
        match self {
            Self::PinOn
            | Self::PinOff
            | Self::Wait
            | Self::SignalRed
            | Self::SignalAmber
            | Self::SignalGreen
            | Self::TurnoutThrow
            | Self::TurnoutClose
            | Self::LocoSpeed
            | Self::LocoFwd
            | Self::LocoRev => {
                &IntrinsicSig { params: &[PrimitiveType::Int], returns: PrimitiveType::Void }
            }
            Self::SignalIsRed
            | Self::SignalIsAmber
            | Self::SignalIsGreen
            | Self::TurnoutIsThrown
            | Self::TurnoutIsClosed
            | Self::SensorActive
            | Self::SensorNotActive => {
                &IntrinsicSig { params: &[PrimitiveType::Int], returns: PrimitiveType::Bool }
            }
            Self::LocoStop => {
                &IntrinsicSig { params: &[], returns: PrimitiveType::Void }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All intrinsic variants in canonical order.
    const ALL_VARIANTS: &[IntrinsicKind] = &[
        IntrinsicKind::PinOn,
        IntrinsicKind::PinOff,
        IntrinsicKind::Wait,
        IntrinsicKind::SignalRed,
        IntrinsicKind::SignalAmber,
        IntrinsicKind::SignalGreen,
        IntrinsicKind::SignalIsRed,
        IntrinsicKind::SignalIsAmber,
        IntrinsicKind::SignalIsGreen,
        IntrinsicKind::TurnoutThrow,
        IntrinsicKind::TurnoutClose,
        IntrinsicKind::TurnoutIsThrown,
        IntrinsicKind::TurnoutIsClosed,
        IntrinsicKind::SensorActive,
        IntrinsicKind::SensorNotActive,
        IntrinsicKind::LocoSpeed,
        IntrinsicKind::LocoFwd,
        IntrinsicKind::LocoRev,
        IntrinsicKind::LocoStop,
    ];

    /// Ensure every variant round-trips through `from_name`/`name`.
    #[test]
    fn round_trip() {
        for variant in ALL_VARIANTS {
            let name = variant.name();
            let back = IntrinsicKind::from_name(name);
            assert_eq!(back, Some(*variant), "round-trip failed for {name}");
        }
    }

    #[test]
    fn from_name_unknown() {
        assert_eq!(IntrinsicKind::from_name("not_an_intrinsic"), None);
        assert_eq!(IntrinsicKind::from_name(""), None);
    }

    #[test]
    fn has_side_effects_commands() {
        assert!(IntrinsicKind::PinOn.has_side_effects());
        assert!(IntrinsicKind::PinOff.has_side_effects());
        assert!(IntrinsicKind::Wait.has_side_effects());
        assert!(IntrinsicKind::SignalRed.has_side_effects());
        assert!(IntrinsicKind::SignalAmber.has_side_effects());
        assert!(IntrinsicKind::SignalGreen.has_side_effects());
        assert!(IntrinsicKind::TurnoutThrow.has_side_effects());
        assert!(IntrinsicKind::TurnoutClose.has_side_effects());
        assert!(IntrinsicKind::LocoSpeed.has_side_effects());
        assert!(IntrinsicKind::LocoFwd.has_side_effects());
        assert!(IntrinsicKind::LocoRev.has_side_effects());
        assert!(IntrinsicKind::LocoStop.has_side_effects());
    }

    #[test]
    fn has_side_effects_queries() {
        assert!(!IntrinsicKind::SignalIsRed.has_side_effects());
        assert!(!IntrinsicKind::SignalIsAmber.has_side_effects());
        assert!(!IntrinsicKind::SignalIsGreen.has_side_effects());
        assert!(!IntrinsicKind::TurnoutIsThrown.has_side_effects());
        assert!(!IntrinsicKind::TurnoutIsClosed.has_side_effects());
        assert!(!IntrinsicKind::SensorActive.has_side_effects());
        assert!(!IntrinsicKind::SensorNotActive.has_side_effects());
    }

    #[test]
    fn exrail_command_names() {
        assert_eq!(IntrinsicKind::PinOn.exrail_command(), "SET");
        assert_eq!(IntrinsicKind::PinOff.exrail_command(), "RESET");
        assert_eq!(IntrinsicKind::Wait.exrail_command(), "DELAY");
        assert_eq!(IntrinsicKind::SignalRed.exrail_command(), "RED");
        assert_eq!(IntrinsicKind::SignalAmber.exrail_command(), "AMBER");
        assert_eq!(IntrinsicKind::SignalGreen.exrail_command(), "GREEN");
        assert_eq!(IntrinsicKind::SignalIsRed.exrail_command(), "IFRED");
        assert_eq!(IntrinsicKind::SignalIsAmber.exrail_command(), "IFAMBER");
        assert_eq!(IntrinsicKind::SignalIsGreen.exrail_command(), "IFGREEN");
        assert_eq!(IntrinsicKind::TurnoutThrow.exrail_command(), "THROW");
        assert_eq!(IntrinsicKind::TurnoutClose.exrail_command(), "CLOSE");
        assert_eq!(IntrinsicKind::TurnoutIsThrown.exrail_command(), "IFTHROWN");
        assert_eq!(IntrinsicKind::TurnoutIsClosed.exrail_command(), "IFCLOSED");
        assert_eq!(IntrinsicKind::SensorActive.exrail_command(), "IF");
        assert_eq!(IntrinsicKind::SensorNotActive.exrail_command(), "IFNOT");
        assert_eq!(IntrinsicKind::LocoSpeed.exrail_command(), "SPEED");
        assert_eq!(IntrinsicKind::LocoFwd.exrail_command(), "FWD");
        assert_eq!(IntrinsicKind::LocoRev.exrail_command(), "REV");
        assert_eq!(IntrinsicKind::LocoStop.exrail_command(), "STOP");
    }

    #[test]
    fn signature_query_returns_bool() {
        assert_eq!(
            IntrinsicKind::SignalIsRed.signature().returns,
            PrimitiveType::Bool
        );
        assert_eq!(
            IntrinsicKind::SensorActive.signature().returns,
            PrimitiveType::Bool
        );
        assert_eq!(
            IntrinsicKind::TurnoutIsClosed.signature().returns,
            PrimitiveType::Bool
        );
    }

    #[test]
    fn signature_command_returns_void() {
        assert_eq!(
            IntrinsicKind::PinOn.signature().returns,
            PrimitiveType::Void
        );
        assert_eq!(
            IntrinsicKind::Wait.signature().returns,
            PrimitiveType::Void
        );
        assert_eq!(
            IntrinsicKind::LocoStop.signature().returns,
            PrimitiveType::Void
        );
    }

    #[test]
    fn signature_param_count() {
        assert_eq!(IntrinsicKind::PinOn.signature().params.len(), 1);
        assert_eq!(IntrinsicKind::SensorActive.signature().params.len(), 1);
        assert_eq!(IntrinsicKind::LocoStop.signature().params.len(), 0);
    }

    #[test]
    fn signature_param_type() {
        assert_eq!(
            IntrinsicKind::PinOn.signature().params[0],
            PrimitiveType::Int
        );
        assert_eq!(
            IntrinsicKind::SignalIsRed.signature().params[0],
            PrimitiveType::Int
        );
    }

    #[test]
    fn variant_count() {
        assert_eq!(ALL_VARIANTS.len(), 19);
    }

    #[test]
    fn from_name_round_trips() {
        // Test a sampling of from_name → name consistency
        for name in &[
            "pin_on", "wait", "signal_red", "signal_is_green", "turnout_throw",
            "turnout_is_closed", "sensor_active", "sensor_not_active", "loco_speed",
            "loco_stop",
        ] {
            let kind = IntrinsicKind::from_name(name).unwrap();
            assert_eq!(kind.name(), *name);
        }
    }
}

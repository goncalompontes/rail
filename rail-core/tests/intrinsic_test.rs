//! GREEN phase: integration tests for `IntrinsicKind`.

use rail_core::intrinsic::{IntrinsicKind, PrimitiveType};

#[test]
fn test_from_name_pin_on() {
    assert_eq!(IntrinsicKind::from_name("pin_on"), Some(IntrinsicKind::PinOn));
}

#[test]
fn test_from_name_signal_red() {
    assert_eq!(
        IntrinsicKind::from_name("signal_red"),
        Some(IntrinsicKind::SignalRed)
    );
}

#[test]
fn test_from_name_wait() {
    assert_eq!(IntrinsicKind::from_name("wait"), Some(IntrinsicKind::Wait));
}

#[test]
fn test_from_name_unknown() {
    assert_eq!(IntrinsicKind::from_name("nonexistent"), None);
}

#[test]
fn test_name_roundtrip() {
    let variants = [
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
    for variant in &variants {
        assert_eq!(
            IntrinsicKind::from_name(variant.name()),
            Some(*variant),
            "roundtrip failed for {:?}",
            variant.name(),
        );
    }
}

#[test]
fn test_has_side_effects_pin_on() {
    assert!(IntrinsicKind::PinOn.has_side_effects());
}

#[test]
fn test_has_side_effects_sensor_active() {
    assert!(!IntrinsicKind::SensorActive.has_side_effects());
}

#[test]
fn test_has_side_effects_signal_is_red() {
    assert!(!IntrinsicKind::SignalIsRed.has_side_effects());
}

#[test]
fn test_exrail_command_pin_on() {
    assert_eq!(IntrinsicKind::PinOn.exrail_command(), "SET");
}

#[test]
fn test_exrail_command_wait() {
    assert_eq!(IntrinsicKind::Wait.exrail_command(), "DELAY");
}

#[test]
fn test_signature_sensor_active_returns_bool() {
    assert_eq!(
        IntrinsicKind::SensorActive.signature().returns,
        PrimitiveType::Bool
    );
}

#[test]
fn test_signature_pin_on_returns_void() {
    assert_eq!(
        IntrinsicKind::PinOn.signature().returns,
        PrimitiveType::Void
    );
}

#[test]
fn test_signature_loco_stop_no_params() {
    assert_eq!(IntrinsicKind::LocoStop.signature().params.len(), 0);
}

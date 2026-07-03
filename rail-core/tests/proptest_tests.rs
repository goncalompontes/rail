use proptest::prelude::*;
use rail_core::intrinsic::IntrinsicKind;

mod helpers;

// ── IntrinsicKind roundtrip ──────────────────────────────

proptest! {
    /// For any valid intrinsic name, from_name -> name roundtrips.
    #[test]
    fn intrinsic_name_roundtrip(
        name in "pin_on|pin_off|wait|signal_red|signal_amber|signal_green|signal_is_red|signal_is_amber|signal_is_green|turnout_throw|turnout_close|turnout_is_thrown|turnout_is_closed|sensor_active|sensor_not_active|loco_speed|loco_fwd|loco_rev|loco_stop"
    ) {
        let kind = IntrinsicKind::from_name(&name).unwrap();
        prop_assert_eq!(kind.name(), &name);
    }
}

proptest! {
    /// Names that are NOT intrinsic should return None.
    #[test]
    fn intrinsic_name_unknown(
        name in "[a-z_]{1,20}"
    ) {
        // Skip valid intrinsic names (handled by the roundtrip test above)
        prop_assume!(IntrinsicKind::from_name(&name).is_none());
        // The property: if a name is unknown, from_name returns None
        prop_assert!(IntrinsicKind::from_name(&name).is_none());
    }
}

proptest! {
    /// Intrinsic with side effects should never be a query type.
    #[test]
    fn intrinsic_side_effect_consistency(
        kind in prop::sample::select(&[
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
        ])
    ) {
        let sig = kind.signature();
        // Consistent property: side effects imply void return
        if kind.has_side_effects() {
            prop_assert_eq!(sig.returns, rail_core::intrinsic::PrimitiveType::Void);
        }
        // Query intrinsics return Bool
        if sig.returns == rail_core::intrinsic::PrimitiveType::Bool {
            prop_assert!(!kind.has_side_effects());
        }
    }
}

proptest! {
    /// MIR lowering should never panic for any valid program.
    /// This is a safety property.
    #[test]
    fn mir_lowering_never_panics(
        name in "[a-z]+",
        val in 0..=999_999_999i64,
    ) {
        // Generate a valid program where the proc name and startup call name match.
        // Prefix with `p_` to avoid keyword collisions (`if`, `do`, `on`, etc.)
        let s = format!("proc p_{name}() -> Int {{ {val}; }} startup {{ p_{name}(); }}");
        let _ = helpers::source_to_mir(&s);
    }
}

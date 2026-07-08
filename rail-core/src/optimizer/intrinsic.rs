//! EXRAIL intrinsics — typed representations of EXRAIL operations emitted
//! during HIR→MIR lowering.
//!
//! Each [`ExrailIntrinsic`] variant can lower itself to one or more
//! [`codegen::exrail::Inst`] values when provided with its call-site
//! arguments at lowering time.

use crate::ast::Literal;
use crate::codegen::exrail::ir::Inst;
use crate::codegen::exrail::{LocoId, SignalId, SpeedValue, TurnoutId, VPin};
use crate::optimizer::types::{LowerError, LowerErrorKind, Value};

/// A compile-time EXRAIL declaration that becomes a `Definition` variant
/// in the EXRAIL IR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExrailDefinition {
    /// A standard turnout (switch point).
    Turnout { id: u32, pin: u16 },
    /// A servo-controlled turnout.
    ServoTurnout { id: u32, pin: u16 },
    /// A pin-controlled turnout.
    PinTurnout { id: u32, pin: u16 },
    /// A sensor input.
    Sensor { id: u32, pin: u16 },
    /// A signal aspect.
    Signal { id: u32, pin: u16 },
    /// A route (collection of turnouts set together).
    Route { id: u32, pin: u16 },
    /// A roster entry (locomotive).
    Roster { id: u32, address: u16 },
}

/// Intrinsic operations that the EXRAIL codegen pass knows how to lower.
///
/// These are emitted by the MIR builder when it recognizes calls to known
/// EXRAIL built-in commands. Call-site arguments are passed to [`lower()`]
/// separately, keeping the intrinsic enum free of per-call data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExrailIntrinsic {
    // Layout definitions (compile-time declarations)
    /// Emit a `Definition` in the EXRAIL output.
    Define(ExrailDefinition),

    // Turnout operations
    /// Switch a turnout to the thrown position.
    Throw,
    /// Switch a turnout to the closed position.
    Close,
    /// Toggle a turnout between thrown and closed.
    Toggle,

    // Loco operations
    /// Send a locomotive forward.
    Fwd,
    /// Send a locomotive in reverse.
    Rev,
    /// Set locomotive speed.
    Speed,

    // Signal operations
    /// Set a signal to red.
    Red,
    /// Set a signal to green.
    Green,
    /// Set a signal to amber.
    Amber,

    // Output operations
    /// Set an output on.
    Set,
    /// Reset an output (turn off).
    Reset,

    // Timing
    /// Delay execution by the given number of milliseconds.
    Delay,
    /// Wait for a sensor/input to be triggered (placeholder — lowers to
    /// [`Inst::Delay(0)`]).
    Wait,
}

impl ExrailIntrinsic {
    /// Map an interned string name to the corresponding [`ExrailIntrinsic`] variant.
    ///
    /// Returns `None` if the name doesn't match any known intrinsic.
    #[must_use]
    pub fn from_name(name: lasso::Spur) -> Option<ExrailIntrinsic> {
        match () {
            () if name == crate::interner::intern("Throw") => Some(ExrailIntrinsic::Throw),
            () if name == crate::interner::intern("Close") => Some(ExrailIntrinsic::Close),
            () if name == crate::interner::intern("Toggle") => Some(ExrailIntrinsic::Toggle),
            () if name == crate::interner::intern("Fwd") => Some(ExrailIntrinsic::Fwd),
            () if name == crate::interner::intern("Rev") => Some(ExrailIntrinsic::Rev),
            () if name == crate::interner::intern("Speed") => Some(ExrailIntrinsic::Speed),
            () if name == crate::interner::intern("Red") => Some(ExrailIntrinsic::Red),
            () if name == crate::interner::intern("Green") => Some(ExrailIntrinsic::Green),
            () if name == crate::interner::intern("Amber") => Some(ExrailIntrinsic::Amber),
            () if name == crate::interner::intern("Set") => Some(ExrailIntrinsic::Set),
            () if name == crate::interner::intern("Reset") => Some(ExrailIntrinsic::Reset),
        () if name == crate::interner::intern("Delay") => Some(ExrailIntrinsic::Delay),
        () if name == crate::interner::intern("Wait") => Some(ExrailIntrinsic::Wait),
        () => None,
        }
    }

    /// Lower this intrinsic to one or more EXRAIL [`Inst`] values.
    ///
    /// `args` provides the call-site argument values. In practice these are
    /// always compile-time constants (`Value::Const(Literal::Int(n))`).
    /// Most intrinsics consume `args[0]`; [`Speed`](ExrailIntrinsic::Speed)
    /// consumes `args[0]` (loco id) and `args[1]` (speed).
    /// [`Define`](ExrailIntrinsic::Define) ignores args entirely.
    ///
    /// # Errors
    /// Returns [`LowerErrorKind::IntrinsicArgMissing`] when a required argument
    /// is absent or not a compile-time constant.
    /// Returns [`LowerErrorKind::IntrinsicArgOverflow`] when an argument value
    /// exceeds the range of the target EXRAIL operand type.
    pub fn lower(&self, args: &[Value<'_>]) -> Result<Vec<Inst>, LowerError> {
        /// Extract the first argument as a `u32`, or return an error.
        fn arg_u32(args: &[Value<'_>], arg_idx: usize) -> Result<u32, LowerError> {
            let val = args.get(arg_idx).ok_or(LowerError {
                kind: LowerErrorKind::IntrinsicArgMissing {
                    arg_idx,
                    provided: args.len(),
                },
                span: None,
            })?;
            match val {
                Value::Const(Literal::Int(n)) => {
                    u32::try_from(*n).map_err(|_| LowerError {
                        kind: LowerErrorKind::IntrinsicArgOverflow {
                            arg_idx,
                            value: *n,
                            max: u64::from(u32::MAX),
                        },
                        span: None,
                    })
                }
                _ => Err(LowerError {
                    kind: LowerErrorKind::IntrinsicArgMissing {
                        arg_idx,
                        provided: args.len(),
                    },
                    span: None,
                }),
            }
        }

        /// Extract the first argument as a `u8`, or return an error.
        fn arg_u8(args: &[Value<'_>], arg_idx: usize) -> Result<u8, LowerError> {
            let val = args.get(arg_idx).ok_or(LowerError {
                kind: LowerErrorKind::IntrinsicArgMissing {
                    arg_idx,
                    provided: args.len(),
                },
                span: None,
            })?;
            match val {
                Value::Const(Literal::Int(n)) => {
                    u8::try_from(*n).map_err(|_| LowerError {
                        kind: LowerErrorKind::IntrinsicArgOverflow {
                            arg_idx,
                            value: *n,
                            max: u64::from(u8::MAX),
                        },
                        span: None,
                    })
                }
                _ => Err(LowerError {
                    kind: LowerErrorKind::IntrinsicArgMissing {
                        arg_idx,
                        provided: args.len(),
                    },
                    span: None,
                }),
            }
        }

        /// Extract the first argument as a `u16`, or return an error.
        fn arg_u16(args: &[Value<'_>], arg_idx: usize) -> Result<u16, LowerError> {
            let val = args.get(arg_idx).ok_or(LowerError {
                kind: LowerErrorKind::IntrinsicArgMissing {
                    arg_idx,
                    provided: args.len(),
                },
                span: None,
            })?;
            match val {
                Value::Const(Literal::Int(n)) => {
                    u16::try_from(*n).map_err(|_| LowerError {
                        kind: LowerErrorKind::IntrinsicArgOverflow {
                            arg_idx,
                            value: *n,
                            max: u64::from(u16::MAX),
                        },
                        span: None,
                    })
                }
                _ => Err(LowerError {
                    kind: LowerErrorKind::IntrinsicArgMissing {
                        arg_idx,
                        provided: args.len(),
                    },
                    span: None,
                }),
            }
        }

        match self {
            ExrailIntrinsic::Throw => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Throw(TurnoutId::from(id))])
            }
            ExrailIntrinsic::Close => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Close(TurnoutId::from(id))])
            }
            ExrailIntrinsic::Fwd => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Fwd(LocoId::from(id))])
            }
            ExrailIntrinsic::Rev => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Rev(LocoId::from(id))])
            }
            ExrailIntrinsic::Speed => {
                let id = arg_u32(args, 0)?;
                let speed = arg_u8(args, 1)?;
                Ok(vec![Inst::Speed(
                    LocoId::from(id),
                    SpeedValue::from(speed),
                )])
            }
            ExrailIntrinsic::Set => {
                let id = arg_u16(args, 0)?;
                Ok(vec![Inst::Set(VPin::from(id))])
            }
            ExrailIntrinsic::Reset => {
                let id = arg_u16(args, 0)?;
                Ok(vec![Inst::Reset(VPin::from(id))])
            }
            ExrailIntrinsic::Red => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Red(SignalId::from(id))])
            }
            ExrailIntrinsic::Green => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Green(SignalId::from(id))])
            }
            ExrailIntrinsic::Amber => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Amber(SignalId::from(id))])
            }
            ExrailIntrinsic::Delay => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::Delay(id)])
            }
            ExrailIntrinsic::Wait => {
                // Placeholder: no dedicated Inst::Wait yet, lower to Delay(0).
                let _id = arg_u32(args, 0)?;
                Ok(vec![Inst::Delay(0)])
            }
            ExrailIntrinsic::Toggle => {
                let id = arg_u32(args, 0)?;
                Ok(vec![Inst::ToggleTurnout(TurnoutId::from(id))])
            }
            // Definitions are compile-time declarations — collected separately
            ExrailIntrinsic::Define(_) => Ok(vec![]),
        }
    }
}

// -- tests --
#[cfg(test)]
mod tests {
    #![allow(clippy::no_effect_underscore_binding, clippy::used_underscore_binding)]
    use crate::ast::Literal;
    use crate::codegen::exrail::ir::Inst;
    use crate::codegen::exrail::{LocoId, SignalId, SpeedValue, TurnoutId, VPin};
    use crate::optimizer::mir::{Op, Value};

    // ── ExrailIntrinsic::lower() tests ───────────────────────────

    #[test]
    fn test_intrinsic_throw_lowers() {
        let result =
            super::ExrailIntrinsic::Throw.lower(&[Value::Const(Literal::Int(1))])
            .unwrap();
        assert_eq!(result, vec![Inst::Throw(TurnoutId::from(1u32))]);
    }

    #[test]
    fn test_intrinsic_close_lowers() {
        let result =
            super::ExrailIntrinsic::Close.lower(&[Value::Const(Literal::Int(2))])
            .unwrap();
        assert_eq!(result, vec![Inst::Close(TurnoutId::from(2u32))]);
    }

    #[test]
    fn test_intrinsic_fwd_lowers() {
        let result =
            super::ExrailIntrinsic::Fwd.lower(&[Value::Const(Literal::Int(5))])
            .unwrap();
        assert_eq!(result, vec![Inst::Fwd(LocoId::from(5u32))]);
    }

    #[test]
    fn test_intrinsic_rev_lowers() {
        let result =
            super::ExrailIntrinsic::Rev.lower(&[Value::Const(Literal::Int(5))])
            .unwrap();
        assert_eq!(result, vec![Inst::Rev(LocoId::from(5u32))]);
    }

    #[test]
    fn test_intrinsic_speed_lowers() {
        let result = super::ExrailIntrinsic::Speed.lower(&[
            Value::Const(Literal::Int(5)),
            Value::Const(Literal::Int(64)),
        ])
        .unwrap();
        assert_eq!(
            result,
            vec![Inst::Speed(LocoId::from(5u32), SpeedValue::from(64u8))]
        );
    }

    #[test]
    fn test_intrinsic_set_lowers() {
        let result =
            super::ExrailIntrinsic::Set.lower(&[Value::Const(Literal::Int(42))])
            .unwrap();
        assert_eq!(result, vec![Inst::Set(VPin::from(42u16))]);
    }

    #[test]
    fn test_intrinsic_reset_lowers() {
        let result =
            super::ExrailIntrinsic::Reset.lower(&[Value::Const(Literal::Int(42))])
            .unwrap();
        assert_eq!(result, vec![Inst::Reset(VPin::from(42u16))]);
    }

    #[test]
    fn test_intrinsic_red_lowers() {
        let result =
            super::ExrailIntrinsic::Red.lower(&[Value::Const(Literal::Int(1))])
            .unwrap();
        assert_eq!(result, vec![Inst::Red(SignalId::from(1u32))]);
    }

    #[test]
    fn test_intrinsic_green_lowers() {
        let result =
            super::ExrailIntrinsic::Green.lower(&[Value::Const(Literal::Int(1))])
            .unwrap();
        assert_eq!(result, vec![Inst::Green(SignalId::from(1u32))]);
    }

    #[test]
    fn test_intrinsic_amber_lowers() {
        let result =
            super::ExrailIntrinsic::Amber.lower(&[Value::Const(Literal::Int(1))])
            .unwrap();
        assert_eq!(result, vec![Inst::Amber(SignalId::from(1u32))]);
    }

    #[test]
    fn test_intrinsic_delay_lowers() {
        let result =
            super::ExrailIntrinsic::Delay.lower(&[Value::Const(Literal::Int(500))])
            .unwrap();
        assert_eq!(result, vec![Inst::Delay(500)]);
    }

    #[test]
    fn test_intrinsic_toggle_lowers() {
        let result =
            super::ExrailIntrinsic::Toggle.lower(&[Value::Const(Literal::Int(3))])
            .unwrap();
        assert_eq!(result, vec![Inst::ToggleTurnout(TurnoutId::from(3u32))]);
    }

    #[test]
    fn test_intrinsic_define_lowers_to_empty() {
        let result = super::ExrailIntrinsic::Define(
            super::ExrailDefinition::Turnout { id: 1, pin: 2 },
        )
        .lower(&[])
        .unwrap();
        assert!(result.is_empty());
    }

    // ── Regression tests (overflow / missing-arg rejection) ────────

    #[test]
    fn regression_intrinsic_throw_rejects_overflow() {
        let result = super::ExrailIntrinsic::Throw.lower(&[
            Value::Const(Literal::Int(0x1_0000_0001)),
        ]);
        assert!(result.is_err(), "overflow value should be rejected");
    }

    #[test]
    fn regression_intrinsic_empty_args_returns_error() {
        let result = super::ExrailIntrinsic::Throw.lower(&[]);
        assert!(result.is_err(), "missing args should produce an error");
    }

    #[test]
    fn regression_intrinsic_speed_rejects_u8_overflow() {
        let result = super::ExrailIntrinsic::Speed.lower(&[
            Value::Const(Literal::Int(1)),
            Value::Const(Literal::Int(300)),
        ]);
        assert!(result.is_err(), "speed value 300 exceeds u8 range");
    }

    // ── ExrailIntrinsic::from_name() tests ───────────────────────

    #[test]
    fn test_from_name_known_intrinsics() {
        let throw = crate::interner::intern("Throw");
        assert_eq!(
            super::ExrailIntrinsic::from_name(throw),
            Some(super::ExrailIntrinsic::Throw),
        );
        let close = crate::interner::intern("Close");
        assert_eq!(
            super::ExrailIntrinsic::from_name(close),
            Some(super::ExrailIntrinsic::Close),
        );
        let speed = crate::interner::intern("Speed");
        assert_eq!(
            super::ExrailIntrinsic::from_name(speed),
            Some(super::ExrailIntrinsic::Speed),
        );
    }

    #[test]
    fn test_from_name_unknown_returns_none() {
        let unknown = crate::interner::intern("NonExistent");
        assert_eq!(super::ExrailIntrinsic::from_name(unknown), None);
    }

    #[test]
    fn test_from_name_case_sensitive() {
        let lower = crate::interner::intern("throw");
        assert_eq!(super::ExrailIntrinsic::from_name(lower), None);
    }

    // ── ExrailIntrinsic construction ─────────────────────────────

    #[test]
    fn test_exrail_intrinsic_throw_exists() {
        let _intrinsic = super::ExrailIntrinsic::Throw;
    }

    #[test]
    fn test_exrail_intrinsic_close_exists() {
        let _intrinsic = super::ExrailIntrinsic::Close;
    }

    #[test]
    fn test_exrail_intrinsic_fwd_exists() {
        let _intrinsic = super::ExrailIntrinsic::Fwd;
    }

    #[test]
    fn test_exrail_intrinsic_rev_exists() {
        let _intrinsic = super::ExrailIntrinsic::Rev;
    }

    #[test]
    fn test_exrail_intrinsic_speed_exists() {
        let _intrinsic = super::ExrailIntrinsic::Speed;
    }

    #[test]
    fn test_exrail_intrinsic_set_exists() {
        let _intrinsic = super::ExrailIntrinsic::Set;
    }

    #[test]
    fn test_exrail_intrinsic_reset_exists() {
        let _intrinsic = super::ExrailIntrinsic::Reset;
    }

    #[test]
    fn test_exrail_intrinsic_red_exists() {
        let _intrinsic = super::ExrailIntrinsic::Red;
    }

    #[test]
    fn test_exrail_intrinsic_green_exists() {
        let _intrinsic = super::ExrailIntrinsic::Green;
    }

    #[test]
    fn test_exrail_intrinsic_amber_exists() {
        let _intrinsic = super::ExrailIntrinsic::Amber;
    }

    #[test]
    fn test_exrail_intrinsic_delay_exists() {
        let _intrinsic = super::ExrailIntrinsic::Delay;
    }

    #[test]
    fn test_exrail_intrinsic_toggle_exists() {
        let _intrinsic = super::ExrailIntrinsic::Toggle;
    }

    #[test]
    fn test_exrail_intrinsic_define_exists() {
        let _intrinsic = super::ExrailIntrinsic::Define(
            super::ExrailDefinition::Turnout { id: 1, pin: 2 },
        );
    }

    // ── ExrailDefinition construction ────────────────────────────

    #[test]
    fn test_exrail_definition_all_variants() {
        let _turnout = super::ExrailDefinition::Turnout { id: 1, pin: 2 };
        let _sensor = super::ExrailDefinition::Sensor { id: 3, pin: 4 };
        let _signal = super::ExrailDefinition::Signal { id: 5, pin: 6 };
        let _ = (_turnout, _sensor, _signal);
    }

    // ── Op::IntrinsicCall variant ────────────────────────────────

    #[test]
    fn test_op_intrinsic_call_compiles() {
        let _op = Op::IntrinsicCall {
            intrinsic: super::ExrailIntrinsic::Throw,
            args: Vec::<Value<'static>>::new(),
        };
    }
}

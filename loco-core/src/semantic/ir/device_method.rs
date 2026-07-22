//! Single source of truth for builtin device operations.
//!
//! Before this module existed, the same ~20 device-method operations
//! (`turnout.throw()`, `signal.is_red()`, `loco.forward()`, etc.) were
//! named by hand in three separate places that had to be kept in sync
//! manually: [`DeviceMethod`] (the typecheck-time identity tag),
//! [`IntrinsicCall`] (the HIR-time call, one differently-shaped variant
//! per operation), and the `DeviceMethod -> IntrinsicCall` construction
//! match in `semantic/check/builder.rs`. A name landing in one table but
//! not another was a real, previously-hit bug (see
//! `share/docs/COMPILER_REVIEW.md` §3.4) — silently dropped at typecheck
//! time, then a panic three files away at HIR construction.
//!
//! The `device_methods!` macro below generates both `DeviceMethod` and
//! `IntrinsicCall` from one table, so they can't drift apart, and neither
//! can be constructed with the wrong arity for its operation (each
//! `IntrinsicCall` variant keeps its own exact, correctly-typed field
//! set — this deliberately isn't collapsed into a generic
//! `Vec<Id<HirExpr>>` of untyped args, which would make it possible to
//! construct e.g. a `TurnoutThrow` with a bogus extra argument and have
//! the type system say nothing about it).

use crate::core::id::Id;
use crate::semantic::ir::program::HirExpr;

macro_rules! device_methods {
    ($($name:ident($($field:ident: $field_ty:ty),*) = $rail_name:literal;)*) => {
        /// Identifies a builtin device operation independent of its
        /// operands — resolved from a Rail-source method name at
        /// typecheck time, before any `Id<HirExpr>` exists to attach to it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum DeviceMethod { $($name,)* }

        impl DeviceMethod {
            /// Look up a `DeviceMethod` by its Rail source name.
            /// Returns `None` if the name doesn't match any device method.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($rail_name => Some(DeviceMethod::$name),)*
                    _ => None,
                }
            }
        }

        /// A resolved call to a builtin device operation, built once HIR
        /// construction has real `Id<HirExpr>`s for the receiver and any
        /// extra arguments. Each variant's field set is exactly this
        /// operation's real arity — generated from the same table
        /// `DeviceMethod` comes from, so the two can never drift, and
        /// neither can be constructed with the wrong shape.
        #[derive(Debug, Clone, Copy)]
        pub enum IntrinsicCall { $($name { device: Id<HirExpr>, $($field: $field_ty,)* },)* }

        impl IntrinsicCall {
            /// The operation this call performs, independent of its operands.
            #[must_use]
            pub fn method(&self) -> DeviceMethod {
                match self { $(IntrinsicCall::$name { .. } => DeviceMethod::$name,)* }
            }

            /// Builds the correctly-shaped variant for `method` from the
            /// receiver plus the call's argument list (in source order).
            ///
            /// # Panics
            ///
            /// Panics on arity mismatch (too few args for `method`) — by
            /// the time HIR is built, arg count was already validated at
            /// typecheck time (this crate's established "later stages
            /// trust earlier ones" invariant; see `CLAUDE.md`).
            #[must_use]
            pub fn from_method(method: DeviceMethod, device: Id<HirExpr>, args: &[Id<HirExpr>]) -> Self {
                let mut args = args.iter().copied();
                match method {
                    $(DeviceMethod::$name => IntrinsicCall::$name {
                        device,
                        $($field: args.next().expect("IntrinsicCall::from_method: arity mismatch — should have been caught at typecheck"),)*
                    },)*
                }
            }

            /// Visits every child `Id<HirExpr>` (the receiver, then any
            /// extra operands) — used by the optimizer's generic HIR walk.
            pub fn for_each_child(&self, mut f: impl FnMut(Id<HirExpr>)) {
                match self { $(IntrinsicCall::$name { device, $($field,)* } => { f(*device); $(f(*$field);)* })* }
            }

            /// Mutable counterpart of `for_each_child`, for passes that
            /// rewrite ids in place (e.g. after inlining/specialization).
            pub fn for_each_child_mut(&mut self, mut f: impl FnMut(&mut Id<HirExpr>)) {
                match self { $(IntrinsicCall::$name { device, $($field,)* } => { f(device); $(f($field);)* })* }
            }
        }
    };
}

device_methods! {
    TurnoutThrow() = "throw";
    TurnoutClose() = "close";
    TurnoutIsClosed() = "is_closed";
    TurnoutIsThrown() = "is_thrown";
    SignalRed() = "red";
    SignalGreen() = "green";
    SignalAmber() = "amber";
    SignalIsRed() = "is_red";
    SignalIsGreen() = "is_green";
    SignalIsAmber() = "is_amber";
    SensorWait() = "wait";
    SensorAt() = "at";
    SensorIsActive() = "is_active";
    SensorAfter(ms: Id<HirExpr>) = "after";
    // Shared with the generic `pin` device type (both resolve identically
    // via `read_vpin`, which reads the receiver's own field data regardless
    // of `DeviceKind`) — `DeviceMethod::from_name` is a flat, receiver-type-
    // agnostic name lookup (see `infer_method_call`), so "latch"/"unlatch"
    // can only ever map to one variant each, not one per device kind.
    Latch() = "latch";
    Unlatch() = "unlatch";
    SensorWaitGte(value: Id<HirExpr>) = "wait_gte";
    SensorWaitLt(value: Id<HirExpr>) = "wait_lt";
    SensorWaitTimeout(ms: Id<HirExpr>) = "wait_timeout";
    SignalWaitRed() = "wait_red";
    SignalBlinkRed(on_ms: Id<HirExpr>, off_ms: Id<HirExpr>) = "blink_red";
    SignalBlinkAmber(on_ms: Id<HirExpr>, off_ms: Id<HirExpr>) = "blink_amber";
    SignalBlinkGreen(on_ms: Id<HirExpr>, off_ms: Id<HirExpr>) = "blink_green";
    SignalFadeRed(value: Id<HirExpr>, ms: Id<HirExpr>) = "fade_red";
    SignalFadeAmber(value: Id<HirExpr>, ms: Id<HirExpr>) = "fade_amber";
    SignalFadeGreen(value: Id<HirExpr>, ms: Id<HirExpr>) = "fade_green";
    PinSet() = "set";
    PinReset() = "reset";
    PinBlink(on_ms: Id<HirExpr>, off_ms: Id<HirExpr>) = "blink";
    PinFade(value: Id<HirExpr>, ms: Id<HirExpr>) = "fade";
    PinServo(position: Id<HirExpr>, profile: Id<HirExpr>, duration: Id<HirExpr>) = "servo";
    LocoForward(speed: Id<HirExpr>) = "forward";
    LocoReverse(speed: Id<HirExpr>) = "reverse";
    LocoStop() = "stop";
    LocoSetSpeed(speed: Id<HirExpr>) = "set_speed";
    LocoFunctionOn(n: Id<HirExpr>) = "function_on";
    LocoFunctionOff(n: Id<HirExpr>) = "function_off";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_name_resolves_every_generated_variant() {
        assert_eq!(DeviceMethod::from_name("throw"), Some(DeviceMethod::TurnoutThrow));
        assert_eq!(DeviceMethod::from_name("is_active"), Some(DeviceMethod::SensorIsActive));
        assert_eq!(DeviceMethod::from_name("function_off"), Some(DeviceMethod::LocoFunctionOff));
        assert_eq!(DeviceMethod::from_name("nonexistent"), None);
    }

    #[test]
    fn intrinsic_call_method_roundtrips() {
        let ic = IntrinsicCall::TurnoutThrow { device: Id::new(0) };
        assert_eq!(ic.method(), DeviceMethod::TurnoutThrow);
    }

    #[test]
    fn from_method_builds_zero_arity_call() {
        let ic = IntrinsicCall::from_method(DeviceMethod::TurnoutThrow, Id::new(0), &[]);
        assert!(matches!(ic, IntrinsicCall::TurnoutThrow { .. }));
    }

    #[test]
    fn from_method_builds_one_arity_call() {
        let device = Id::new(0);
        let speed = Id::new(1);
        let ic = IntrinsicCall::from_method(DeviceMethod::LocoForward, device, &[speed]);
        match ic {
            IntrinsicCall::LocoForward { device: d, speed: s } => {
                assert_eq!(d, device);
                assert_eq!(s, speed);
            }
            other => panic!("expected LocoForward, got {other:?}"),
        }
    }

    #[test]
    fn for_each_child_visits_device_and_extra_arg() {
        let ic = IntrinsicCall::SensorAfter { device: Id::new(0), ms: Id::new(1) };
        let mut seen = Vec::new();
        ic.for_each_child(|id| seen.push(id));
        assert_eq!(seen, vec![Id::new(0), Id::new(1)]);
    }

    #[test]
    fn for_each_child_visits_only_device_when_no_extra_arg() {
        let ic = IntrinsicCall::TurnoutClose { device: Id::new(0) };
        let mut seen = Vec::new();
        ic.for_each_child(|id| seen.push(id));
        assert_eq!(seen, vec![Id::new(0)]);
    }

    #[test]
    fn for_each_child_mut_rewrites_in_place() {
        let mut ic = IntrinsicCall::LocoFunctionOn { device: Id::new(0), n: Id::new(1) };
        ic.for_each_child_mut(|id| *id = Id::new(id.index() + 10));
        match ic {
            IntrinsicCall::LocoFunctionOn { device, n } => {
                assert_eq!(device, Id::new(10));
                assert_eq!(n, Id::new(11));
            }
            other => panic!("expected LocoFunctionOn, got {other:?}"),
        }
    }
}

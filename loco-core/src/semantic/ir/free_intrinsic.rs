//! Single source of truth for builtin free (non-device) functions.
//!
//! Sibling to [`device_method`](super::device_method)'s `device_methods!`
//! macro, but for builtin calls with no device receiver — `delay(1000)`,
//! not `t.throw()`. Registered as ordinary global procs (see
//! `semantic/env/builtins.rs`'s `FREE_INTRINSICS` table) so name
//! resolution and typecheck-time arity/type checking fall out of the
//! existing plain-proc-call machinery for free; `HirBuilder` recognizes a
//! `Call` to one of these builtin proc names and builds a
//! `FreeIntrinsicCall` instead of an ordinary `HirExprKind::Call`.

use crate::core::id::Id;
use crate::semantic::ir::program::HirExpr;

macro_rules! free_intrinsics {
    ($($name:ident($($field:ident: $field_ty:ty),*) = $rail_name:literal;)*) => {
        /// Identifies a builtin free function independent of its
        /// arguments — resolved from a Rail source proc name.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum FreeIntrinsic { $($name,)* }

        impl FreeIntrinsic {
            /// Look up a `FreeIntrinsic` by its Rail source proc name.
            /// Returns `None` if the name doesn't match any free intrinsic.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($rail_name => Some(FreeIntrinsic::$name),)*
                    _ => None,
                }
            }
        }

        /// A resolved call to a builtin free function, built once HIR
        /// construction has real `Id<HirExpr>`s for its arguments.
        #[derive(Debug, Clone, Copy)]
        pub enum FreeIntrinsicCall { $($name { $($field: Id<HirExpr>,)* },)* }

        impl FreeIntrinsicCall {
            /// The intrinsic this call performs, independent of its arguments.
            #[must_use]
            pub fn intrinsic(&self) -> FreeIntrinsic {
                match self { $(FreeIntrinsicCall::$name { .. } => FreeIntrinsic::$name,)* }
            }

            /// Builds the correctly-shaped variant for `intrinsic` from the
            /// call's argument list (in source order).
            ///
            /// # Panics
            ///
            /// Panics on arity mismatch — by the time HIR is built, arg
            /// count was already validated at typecheck time (this
            /// crate's established "later stages trust earlier ones"
            /// invariant; see `CLAUDE.md`), the same way
            /// `IntrinsicCall::from_method` trusts its caller.
            #[must_use]
            pub fn from_intrinsic(intrinsic: FreeIntrinsic, args: &[Id<HirExpr>]) -> Self {
                let mut args = args.iter().copied();
                match intrinsic {
                    $(FreeIntrinsic::$name => FreeIntrinsicCall::$name {
                        $($field: args.next().expect("FreeIntrinsicCall::from_intrinsic: arity mismatch — should have been caught at typecheck"),)*
                    },)*
                }
            }

            /// Visits every child `Id<HirExpr>` — used by the optimizer's
            /// generic HIR walk.
            pub fn for_each_child(&self, mut f: impl FnMut(Id<HirExpr>)) {
                match self { $(FreeIntrinsicCall::$name { $($field,)* } => { $(f(*$field);)* })* }
            }

            /// Mutable counterpart of `for_each_child`, for passes that
            /// rewrite ids in place.
            pub fn for_each_child_mut(&mut self, mut f: impl FnMut(&mut Id<HirExpr>)) {
                match self { $(FreeIntrinsicCall::$name { $($field,)* } => { $(f($field);)* })* }
            }
        }
    };
}

free_intrinsics! {
    Delay(ms: Id<HirExpr>) = "delay";
    DelayMins(mins: Id<HirExpr>) = "delay_mins";
    DelayRandom(min_ms: Id<HirExpr>, max_ms: Id<HirExpr>) = "delay_random";
    PowerOn() = "poweron";
    PowerOff() = "poweroff";
    Join() = "join";
    Unjoin() = "unjoin";
    ReadLoco() = "read_loco";
    Print(msg: Id<HirExpr>) = "print";
    Serial(msg: Id<HirExpr>) = "serial";
    SetLoco(addr: Id<HirExpr>) = "set_loco";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_name_resolves_every_generated_variant() {
        assert_eq!(FreeIntrinsic::from_name("delay"), Some(FreeIntrinsic::Delay));
        assert_eq!(FreeIntrinsic::from_name("delay_mins"), Some(FreeIntrinsic::DelayMins));
        assert_eq!(FreeIntrinsic::from_name("delay_random"), Some(FreeIntrinsic::DelayRandom));
        assert_eq!(FreeIntrinsic::from_name("nonexistent"), None);
    }

    #[test]
    fn intrinsic_call_intrinsic_roundtrips() {
        let fc = FreeIntrinsicCall::Delay { ms: Id::new(0) };
        assert_eq!(fc.intrinsic(), FreeIntrinsic::Delay);
    }

    #[test]
    fn from_intrinsic_builds_one_arity_call() {
        let ms = Id::new(0);
        let fc = FreeIntrinsicCall::from_intrinsic(FreeIntrinsic::Delay, &[ms]);
        match fc {
            FreeIntrinsicCall::Delay { ms: m } => assert_eq!(m, ms),
            other => panic!("expected Delay, got {other:?}"),
        }
    }

    #[test]
    fn from_intrinsic_builds_two_arity_call() {
        let min_ms = Id::new(0);
        let max_ms = Id::new(1);
        let fc = FreeIntrinsicCall::from_intrinsic(FreeIntrinsic::DelayRandom, &[min_ms, max_ms]);
        match fc {
            FreeIntrinsicCall::DelayRandom { min_ms: mn, max_ms: mx } => {
                assert_eq!(mn, min_ms);
                assert_eq!(mx, max_ms);
            }
            other => panic!("expected DelayRandom, got {other:?}"),
        }
    }

    #[test]
    fn for_each_child_visits_all_args() {
        let fc = FreeIntrinsicCall::DelayRandom { min_ms: Id::new(0), max_ms: Id::new(1) };
        let mut seen = Vec::new();
        fc.for_each_child(|id| seen.push(id));
        assert_eq!(seen, vec![Id::new(0), Id::new(1)]);
    }

    #[test]
    fn for_each_child_mut_rewrites_in_place() {
        let mut fc = FreeIntrinsicCall::Delay { ms: Id::new(0) };
        fc.for_each_child_mut(|id| *id = Id::new(id.index() + 10));
        match fc {
            FreeIntrinsicCall::Delay { ms } => assert_eq!(ms, Id::new(10)),
            other => panic!("expected Delay, got {other:?}"),
        }
    }
}

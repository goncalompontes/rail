//! Type-safe newtype wrappers for EXRAIL values with range invariants.
//!
//! Every EXRAIL value has a documented range. These types enforce those
//! ranges at construction time via checked `new()` constructors, so once
//! you have a value you know it's valid.

use std::fmt;

// ── Macro for checked newtypes ────────────────────────────

macro_rules! checked_int {
    ($name:ident, $inner:ty, $max:expr, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name($inner);

        impl $name {
            /// Try to create a value. Returns `None` if out of range.
            #[must_use]
            #[allow(unused_comparisons)]
            pub const fn new(val: $inner) -> Option<Self> {
                if <$inner>::MAX == $max || val <= $max { Some(Self(val)) } else { None }
            }

            /// Create a value, panicking if out of range.
            #[must_use]
            #[allow(unused_comparisons)]
            pub fn new_checked(val: $inner) -> Self {
                assert!(<$inner>::MAX == $max || val <= $max, "{} must be <= {}, got {}", stringify!($name), stringify!($max), val);
                Self(val)
            }

            /// Return the inner value.
            #[must_use]
            pub const fn get(self) -> $inner { self.0 }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

// ── Speed: DCC speed value 0–127 ──────────────────────────
checked_int!(Speed, u8, 127, "DCC speed value 0–127 (0=stop, 1=estop).");

// ── Sequence/Route/Automation ID: 1–32767 ───────────────
checked_int!(SequenceId, u16, 32767, "Sequence/route/automation ID 1–32767 (0 reserved for startup).");

impl SequenceId {
    /// Create ID 1 (first available).
    #[must_use]
    pub const fn first() -> Self { Self(1) }

    /// Bump to the next ID. Returns `None` if overflow (past 32767).
    #[must_use]
    pub fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(v) if v <= 32767 => Some(Self(v)),
            _ => None,
        }
    }
}

// ── Turnout ID: 1–32767 ──────────────────────────────────
checked_int!(TurnoutId, u16, 32767, "Turnout/point ID 1–32767.");

// ── Signal ID: 1–32767 ───────────────────────────────────
checked_int!(SignalId, u16, 32767, "Signal ID 1–32767.");

// ── Loco ID: 1–32767 (DCC address range) ───────────────────
checked_int!(LocoId, u16, 32767, "Loco ID / DCC address 1–32767.");

// ── Sensor ID: 1+ ──────────────────────────────────────────
checked_int!(SensorId, u16, 32767, "Sensor ID 1+.");

// ── Virtual pin: 0+ (LATCH/UNLATCH/RESERVE/FREE can only address <256) ─
checked_int!(VPin, i16, 32767, "Virtual pin number, -32768..32767 (real EXRAIL VPINs are int16_t). `RMFT2::setFlag`/`getFlag` (`LATCH`/`UNLATCH`/`RESERVE`/`FREE`) index a real, fixed-size `flags[256]` array directly by this same VPIN — not a separate id namespace, just a hard <256 cap on this one feature (see `codegen/lower/expr.rs`'s `check_flag_vpin`). Negative values mean an inverted sensor read.");

// ── Block ID: 0–255 (RESERVE/FREE, not yet implemented in Rail) ──
checked_int!(BlockId, u8, 255, "Block ID for `RESERVE`/`FREE`. Despite the name, this is not an independent id namespace — confirmed against CommandStation-EX's own source that `RESERVE(id)`/`FREE(id)` call `setFlag`/`getFlag` directly on `id` as a real VPIN (the same `flags[256]` array `VPin`'s own doc comment describes for `LATCH`/`UNLATCH`), just with a different bit. Kept as its own type here for clarity at call sites once `RESERVE`/`FREE` are implemented, not because the firmware treats it as a separate address space.");

// ── Stash slot ID: 0–255 ──────────────────────────────────
checked_int!(StashId, u8, 255, "Stash slot ID 0–255.");

// ── DCC function index: 0–28 ─────────────────────────────
checked_int!(FuncIdx, u8, 28, "DCC function index 0–28.");

// ── Random percentage: 0–100 ──────────────────────────────
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RandomPct(u8);

impl RandomPct {
    /// Create a value, rejecting 0 (IFRANDOM(0) is meaningless).
    #[must_use]
    pub const fn new(val: u8) -> Option<Self> {
        if val >= 1 && val <= 100 { Some(Self(val)) } else { None }
    }

    /// Create a value, panicking if out of range.
    #[must_use]
    pub fn new_checked(val: u8) -> Self {
        assert!(val >= 1 && val <= 100, "RandomPct must be 1–100, got {val}");
        Self(val)
    }

    /// Return the inner value.
    #[must_use]
    pub const fn get(self) -> u8 { self.0 }
}

impl fmt::Display for RandomPct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ── Delay in milliseconds: 0–(2³²−1) ──────────────────────
checked_int!(DelayMs, u32, 4294967295_u32, "Delay in milliseconds.");

// ── DCC accessory address: 1–511 ─────────────────────────
checked_int!(DccAddress, u16, 511, "DCC accessory decoder address 1–511.");

// ── DCC sub-address: 0–3 ─────────────────────────────────
checked_int!(DccSubaddr, u8, 3, "DCC accessory sub-address 0–3.");

// ── Servo angle: 0–490 (PCA9685 typical is 105–490) ───────
checked_int!(ServoAngle, u16, 490, "Servo angle 0–490. PCA9685 typical range is 105–490.");

// ── Route ID: 1–32767 ─────────────────────────────────────
checked_int!(RouteId, u16, 32767, "Route ID 1–32767.");

// ── Turntable ID: 1+ ─────────────────────────────────────
checked_int!(TurntableId, u16, 32767, "Turntable ID 1+.");

#[cfg(test)]
mod tests {
    use super::VPin;

    /// §5.7 regression: `VPin` used to be `u16` (0..=65535), making
    /// negative VPINs (real EXRAIL's inverted-sensor-read encoding)
    /// unrepresentable, and silently accepting 32768..=65535 (not valid
    /// EXRAIL — the real type is `int16_t`, which those values wrap
    /// negative in the generated C++ with no warning). Now `i16`, matching
    /// the real range exactly.
    #[test]
    fn vpin_represents_negative_values() {
        let v = VPin::new(-5).expect("negative VPINs (inverted read) must be representable");
        assert_eq!(v.get(), -5);
        assert_eq!(v.to_string(), "-5", "must render as a signed decimal, not wrap positive");
    }

    #[test]
    fn vpin_accepts_full_i16_range() {
        assert!(VPin::new(32767).is_some(), "32767 is the real EXRAIL VPIN max");
        assert!(VPin::new(i16::MIN).is_some(), "i16::MIN is representable");
    }

    #[test]
    fn vpin_rejects_nothing_in_i16_range() {
        // Unlike most checked_int! types, VPin's valid range is the FULL
        // i16 domain (max == i16::MAX) — there is no in-range value that
        // should be rejected, and no way to construct an out-of-range
        // i16 to begin with. This test exists mainly to document that
        // invariant explicitly, since it's easy to assume (wrongly) that
        // negative values need special-casing in the macro.
        for n in [i16::MIN, -1, 0, 1, 32767] {
            assert!(VPin::new(n).is_some(), "VPin::new({n}) should always succeed");
        }
    }
}

//! Standard library: embedded `.rail` source files and built-in definitions.
//!
//! Each file in `stdlib/` is embedded at compile time via `include_str!`
//! and registered as a virtual module during compilation. Together they
//! provide intrinsic EXRAIL procedure declarations and device-type
//! composites that user code can import and call.

/// Embedded source for the prelude module.
///
/// Defines all 12 EXRAIL intrinsic procedures with `#[intrinsic(Name)]`
/// annotations. Each proc takes `Int` parameters. The prelude is injected
/// as a virtual module named `"prelude"` during compilation.
pub const PRELUDE_SOURCE: &str = include_str!("stdlib/prelude.rail");

/// Embedded source for the Turnout device type.
pub const TURNOUT_SOURCE: &str = include_str!("stdlib/turnout.rail");

/// Embedded source for the Sensor device type.
pub const SENSOR_SOURCE: &str = include_str!("stdlib/sensor.rail");

/// Embedded source for the Signal device type.
pub const SIGNAL_SOURCE: &str = include_str!("stdlib/signal.rail");

/// Embedded source for the Loco device type.
pub const LOCO_SOURCE: &str = include_str!("stdlib/loco.rail");

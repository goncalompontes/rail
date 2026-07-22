//! Hardware configuration — board types, instances, and TOML parsing.
//!
//! Defines what hardware is available and how many boards are installed.
//! Uses `toml` + `serde` for parsing.

use serde::Deserialize;

// ── Pin kind ─────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum PinKind {
    DigitalIn,
    DigitalOut,
    PWM,
    AnalogIn,
    AnalogOut,
}

// ── HAL driver ───────────────────────────────────────────

/// Identifies which real DCC-EX HAL driver a board type maps to — the literal
/// macro CommandStation-EX expects (`MCP23017`, `PCF8574`, `PCA9685`),
/// distinct from `BoardType.name` (a free-text label the user picks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum HalDriver {
    Mcp23017,
    Pcf8574,
    Pca9685Servo,
}

impl HalDriver {
    /// The literal HAL macro identifier CommandStation-EX expects, e.g.
    /// `HAL(MCP23017, ...)`.
    ///
    /// `Pca9685Servo` maps to the literal identifier `PCA9685` — real
    /// CommandStation-EX's servo-driver class is `class PCA9685pwm` /
    /// documented usage `PCA9685::create(...)` (see `IO_Servo.h`); an
    /// earlier version of this mapping used the fabricated
    /// `Servo_PCA9685`, which doesn't exist anywhere in the firmware and
    /// fails with `'Servo_PCA9685' has not been declared` — caught by
    /// `examples/fuzz_exrail_ir.rs` against real firmware.
    #[must_use]
    pub fn macro_name(self) -> &'static str {
        match self {
            HalDriver::Mcp23017 => "MCP23017",
            HalDriver::Pcf8574 => "PCF8574",
            HalDriver::Pca9685Servo => "PCA9685",
        }
    }
}

// ── Address range ─────────────────────────────────────────

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct AddressRange {
    #[serde(deserialize_with = "deserialize_u8_hex")]
    pub start: u8,
    #[serde(deserialize_with = "deserialize_u8_hex")]
    pub end: u8,
}

// ── Pin capabilities ─────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct PinCapabilities {
    pub kind: Vec<PinKind>,
    pub count: u8,
}

// ── Board type ───────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct BoardType {
    pub name: String,
    pub description: Option<String>,
    pub driver: HalDriver,
    pub address_range: AddressRange,
    pub pins: PinCapabilities,
}

// ── Board instance ───────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct BoardInstance {
    #[serde(rename = "type")]
    pub type_name: String,
    #[serde(default = "one")]
    pub count: u8,
    #[serde(deserialize_with = "deserialize_u8_hex_opt", default)]
    pub address: Option<u8>,
}

const fn one() -> u8 {
    1
}

// ── Top-level config ─────────────────────────────────────

/// Top-level hardware configuration describing the physical I/O layout.
///
/// Specifies available I/O board types (`board`) and how many instances
/// of each are installed (`instance`). The allocator uses this to assign
/// VPINs to device definitions during compilation.
///
/// Parsed from a TOML configuration file using serde deserialization.
#[derive(Debug, Clone, Deserialize)]
pub struct HardwareConfig {
    #[serde(default)]
    pub board: Vec<BoardType>,
    #[serde(default)]
    pub instance: Vec<BoardInstance>,
    /// The first VPIN auto-allocation may hand out. Real DCC-EX convention
    /// reserves low VPINs for onboard Arduino/Mega digital pins — defaults
    /// to 100, but advanced setups may override it.
    #[serde(default = "default_vpin_floor")]
    pub vpin_floor: u16,
}

fn default_vpin_floor() -> u16 {
    100
}

impl Default for HardwareConfig {
    /// An empty configuration (no boards/instances configured), used when
    /// no `hardware.toml` is present at all.
    fn default() -> Self {
        Self {
            board: Vec::new(),
            instance: Vec::new(),
            vpin_floor: default_vpin_floor(),
        }
    }
}

impl HardwareConfig {
    /// Parse hardware config from a TOML string.
    pub fn parse(toml_str: &str) -> Result<Self, Vec<String>> {
        toml::from_str::<Self>(toml_str).map_err(|e| vec![e.to_string()])
    }
}

// ── Hex deserializer ─────────────────────────────────────

/// Deserialize a `u8` from a hex literal like `0x20` or from a plain integer.
fn deserialize_u8_hex<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de;
    struct HexVisitor;
    impl<'de> de::Visitor<'de> for HexVisitor {
        type Value = u8;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a hex integer (0x20) or decimal integer")
        }
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<u8, E> {
            u8::try_from(v).map_err(|_| E::custom("value out of range for u8"))
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<u8, E> {
            u8::try_from(v).map_err(|_| E::custom("value out of range for u8"))
        }
        fn visit_str<E: de::Error>(self, s: &str) -> Result<u8, E> {
            let s = s.trim();
            if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                u8::from_str_radix(hex, 16).map_err(|_| E::custom("invalid hex value"))
            } else {
                s.parse::<u8>()
                    .map_err(|_| E::custom("invalid integer value"))
            }
        }
    }
    deserializer.deserialize_any(HexVisitor)
}

/// Deserialize an `Option<u8>` from a hex literal or plain integer.
fn deserialize_u8_hex_opt<'de, D>(deserializer: D) -> Result<Option<u8>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserialize_u8_hex(deserializer).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_basic_toml() {
        let toml = r#"
[[board]]
name = "MCP23017_16io"
description = "16-channel GPIO expander"
driver = "Mcp23017"
address_range = { start = 0x20, end = 0x27 }
pins = { kind = ["DigitalIn", "DigitalOut"], count = 16 }

[[board]]
name = "PCA9685_16pwm"
description = "16-channel PWM driver"
driver = "Pca9685Servo"
address_range = { start = 0x40, end = 0x7F }
pins = { kind = ["PWM"], count = 16 }

[[instance]]
type = "MCP23017_16io"
count = 2

[[instance]]
type = "PCA9685_16pwm"
address = 0x40
"#;

        let config = HardwareConfig::parse(toml).unwrap();
        assert_eq!(config.board.len(), 2);
        assert_eq!(config.instance.len(), 2);
        assert_eq!(config.board[0].name, "MCP23017_16io");
        assert_eq!(config.board[0].pins.count, 16);
        assert_eq!(config.board[0].address_range.start, 0x20);
        assert_eq!(config.board[0].address_range.end, 0x27);
        assert_eq!(config.instance[0].type_name, "MCP23017_16io");
        assert_eq!(config.instance[0].count, 2);
        assert!(config.instance[1].address.is_some());
    }

    #[test]
    fn parse_empty() {
        let config = HardwareConfig::parse("").unwrap();
        assert!(config.board.is_empty());
        assert!(config.instance.is_empty());
    }

    #[test]
    fn parse_decimal_addresses() {
        let toml = r#"
[[board]]
name = "Test"
description = "decimal test"
driver = "Mcp23017"
address_range = { start = 32, end = 39 }
pins = { kind = ["DigitalIn"], count = 8 }
"#;
        let config = HardwareConfig::parse(toml).unwrap();
        assert_eq!(config.board[0].address_range.start, 32);
        assert_eq!(config.board[0].address_range.end, 39);
    }
}

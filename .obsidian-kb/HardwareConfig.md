# Hardware Configuration

**File:** `loco-core/src/codegen/hw/config.rs`

Hardware is configured via a `hardware.toml` file in the Rail project directory.

```mermaid
classDiagram
    class HardwareConfig["HardwareConfig (hardware.toml)"]

    class BoardType {
        name: Spur
        pins: Vec~(PinKind, u16)~
    }

    class BoardInstance {
        board_type: Spur
        count: usize
        vpin_start: u16
    }

    class PinKind {
        DigitalIn
        DigitalOut
        PWM
        AnalogIn
        AnalogOut
    }

    HardwareConfig --> BoardType: has list of
    HardwareConfig --> BoardInstance: has list of
    BoardInstance --> BoardType: references by name
    BoardType --> PinKind: maps pin kind to physical pin
```

## Data Model

### Board Type
```rust
pub struct BoardType {
    pub name: String,              // e.g., "MCP23017_16io"
    pub description: Option<String>,
    pub address_range: AddressRange,  // I2C address space
    pub pins: PinCapabilities,
}

pub struct AddressRange {
    pub start: u8,                 // e.g., 0x20
    pub end: u8,                   // e.g., 0x27
}

pub struct PinCapabilities {
    pub kind: Vec<PinKind>,        // e.g., ["DigitalIn", "DigitalOut"]
    pub count: u8,                 // e.g., 16
}
```

### Board Instance
```rust
pub struct BoardInstance {
    pub r#type: String,            // References a BoardType name
    pub count: u8,                 // Number of instances (default 1)
    pub address: Option<u8>,       // Explicit I2C address
}
```

### PinKind
```rust
pub enum PinKind {
    DigitalIn,
    DigitalOut,
    PWM,
    AnalogIn,
    AnalogOut,
}
```

## HardwareConfig

```rust
pub struct HardwareConfig {
    pub boards: Vec<BoardType>,
    pub instances: Vec<BoardInstance>,
}
```

## Allocation Flow

**File:** `loco-core/src/codegen/hw/allocator.rs`

1. **Phase 1:** Collect explicitly-addressed instances
2. **Phase 2:** Auto-assign remaining instances to free addresses
3. Each `AllocatedBoard` gets sequential VPIN-offset ranges
4. The [[HardwareAllocation|allocate pass]] walks init bodies, finds device `MakeComposite` nodes, and assigns VPINs via `find_free_pin()` (first board matching `PinKind` with remaining capacity)

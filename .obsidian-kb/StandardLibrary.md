# Standard Library

**File:** `loco-core/src/stdlib.rs`

## Status: DEAD CODE

The `stdlib.rs` file defines five constants via `include_str!` but is **never imported or referenced** by any pipeline stage. The built-in types are instead defined programmatically in [[NameResolution#Built-in Device Types|builtins.rs]].

```mermaid
flowchart TB
    subgraph competing["Competing Mechanisms"]
        direction LR
        prog["Programmatic (ACTIVE)<br/>builtins.rs<br/>Rust data structures +<br/>register_builtins()"]
        rail["Rail Source (DEAD)<br/>stdlib.rs<br/>5 include_str! constants"]
    end

    subgraph rationale["Design Rationale"]
        pr["Chosen because early pipeline<br/>could not parse<br/>complex Rail definitions"]
        rr["More maintainable — changes<br/>don't require recompiling<br/>the compiler"]
    end

    prog --> pr
    rail --> rr

    subgraph side["Side Effects"]
        intrinsic["ProcDef.intrinsic<br/>parsed but never consumed"]
        variants["Unused DeviceKind variants<br/>(PinTurnout, DccTurnout, etc.)"]
    end

    prog -.-> intrinsic
    prog -.-> variants

    style prog fill:#27ae60,color:#fff
    style rail fill:#e74c3c,color:#fff,stroke-dasharray:5 5
```

## What It Contains

```rust
pub const PRELUDE: &str = include_str!("stdlib/prelude.rail");
pub const LOCO: &str = include_str!("stdlib/loco.rail");
pub const SENSOR: &str = include_str!("stdlib/sensor.rail");
pub const SIGNAL: &str = include_str!("stdlib/signal.rail");
pub const TURNOUT: &str = include_str!("stdlib/turnout.rail");
```

## Source Files

Located in `loco-core/src/stdlib/`:

| File | Content |
|---|---|
| `prelude.rail` | Prelude — injected into every module |
| `loco.rail` | Loco device type definition |
| `sensor.rail` | Sensor device type definition |
| `signal.rail` | Signal device type definition |
| `turnout.rail` | Turnout device type definition |

## Design Issue

Two competing mechanisms define the standard library:

1. **Programmatic (active):** `builtins.rs` defines device types as Rust data structures (`DEVICE_TYPES` slice) with fields, methods, and pin requirements injected via `register_builtins()`.

2. **Rail source (dead):** `stdlib.rs` contains Rail source text that was intended to define the same types in the language itself.

The Rail-source approach would be more maintainable (changes don't require recompiling the compiler), but the programmatic approach was used because the earlier pipeline stages could not yet parse complex Rail definitions.

**Resolution:** Either remove the dead code or wire it into the pipeline as the source of truth for built-ins.

## Related Dead Code

The `#[intrinsic(Name)]` proc attribute follows the same pattern: parsed by the parser but **never consumed** by any pipeline stage. This suggests the intended design was for `prelude.rail` to declare device methods as `#[intrinsic(X)]` stubs, which would lower directly to EXRAIL macros. Instead, the lowering goes through the separate hardcoded `DeviceMethod`/`IntrinsicCall` enums.

## Ambiguous Device Variants

The `DeviceKind` enum includes variants (`PinTurnout`, `DccTurnout`, `ServoTurnout`, `VirtualTurnout`, `DccSignal`, `ServoSignal`, `ImplicitLoco`) that are **never produced by `register_builtins`**. These appear only in optimizer allocation-match arms and test helpers, suggesting a planned expansion of the turnout/signal hierarchy that hasn't been surfaced through `builtins.rs` yet.

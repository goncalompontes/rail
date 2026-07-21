# Type System

**File:** `loco-core/src/semantic/ir/ty.rs`

The Rail type system models both standard programming types and domain-specific model railroad concepts.

```mermaid
classDiagram
    class Ty {
        Int
        Float
        Bool
        String
        Char
        Pin
        Condition
        Composite(Id~CompDef~)
        Proc(Id~ProcDef~)
        Device(Id~DeviceDef~)
        Error
        Unit
    }

    class DeviceDef {
        kind: DeviceKind
        fields: SmolVec~Field~
        methods: SmolVec~(Spur, Id~ProcDef~)~
        pin_requirements: Vec~Option~PinKind~~
    }

    class DeviceKind {
        Turnout
        PinTurnout (dead)
        DccTurnout (dead)
        ServoTurnout (dead)
        VirtualTurnout (dead)
        Signal
        DccSignal (dead)
        ServoSignal (dead)
        Sensor
        Loco
        ImplicitLoco (dead)
        Roster
    }

    class ProcDef {
        kind: ProcKind
        name: Spur
        params: SmolVec~Param~
        param_ids: SmolVec~BindId~
        ret: Option~Ty~
    }

    class ProcKind {
        Proc
        Route
        Automation
    }

    class CompDef {
        fields: SmolVec~Field~
        methods: SmolVec~(Spur, Id~ProcDef~)~
    }

    class BindDef {
        Ty
    }

    class PinKind {
        DigitalIn
        DigitalOut
        PWM
        AnalogIn
        AnalogOut
    }

    class DeviceMethod {
        TurnoutThrow
        TurnoutClose
        SignalRed, SignalGreen, SignalAmber
        IsClosed, IsThrown, IsRed, IsGreen, IsAmber, IsActive
        LocoForward, LocoReverse, LocoStop, LocoSetSpeed
        LocoFunctionOn, LocoFunctionOff, LocoWait
    }

    Ty ..> DeviceDef
    Ty ..> CompDef
    Ty ..> ProcDef
    DeviceDef --> DeviceKind
    DeviceDef --> PinKind
    DeviceDef --> DeviceMethod
    ProcDef --> ProcKind
    ProcDef --> Param
    CompDef --> Field
```

## Ty Enum

```rust
pub enum Ty {
    Int,
    Float,
    Bool,
    String,
    Char,
    Pin,          // Hardware pin reference (unresolved or resolved)
    Condition,    // Boolean condition (method calls like is_closed)
    Composite(Id<CompDef>),  // User-defined composite type
    Proc(Id<ProcDef>),        // First-class procedure reference
    Device(Id<DeviceDef>),    // Built-in device type (turnout, signal, etc.)
    Error,                     // Type error sentinel (propagated)
    Unit,                      // Unit type (no value, like void)
}
```

## DeviceDef

```rust
pub struct DeviceDef {
    pub kind: DeviceKind,
    pub fields: SmolVec<Field>,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
    pub pin_requirements: Vec<Option<PinKind>>,
}
```

### DeviceKind

```rust
pub enum DeviceKind {
    Turnout, PinTurnout, DccTurnout, ServoTurnout, VirtualTurnout,
    Signal, DccSignal, ServoSignal,
    Sensor,
    Loco, ImplicitLoco,
    Roster,
}
```

**Note:** `PinTurnout`, `DccTurnout`, `ServoTurnout`, `VirtualTurnout`, `DccSignal`, `ServoSignal`, and `ImplicitLoco` are **never produced by `register_builtins()`** in `builtins.rs`. They exist in the enum but are dead variants — only `Turnout`, `Signal`, `Sensor`, `Loco`, and `Roster` are actually registered. These unused variants appear only in optimizer allocation-match arms and test helpers. See [[KnownIssues]].

### Pin Requirements

Each device type requires specific pin kinds:
- `Turnout`, `Signal` → `DigitalOut`
- `Sensor` → `DigitalIn`
- `Loco`, `Roster` → `None` (no physical pin)

## ProcDef

```rust
pub struct ProcDef {
    pub kind: ProcKind,
    pub name: Spur,
    pub params: SmolVec<Param>,
    pub param_ids: SmolVec<BindId>,
    pub ret: Option<Ty>,
}

pub enum ProcKind {
    Proc,       // Regular procedure
    Route,      // EXRAIL ROUTE
    Automation,  // EXRAIL AUTOMATION
}
```

## CompDef

```rust
pub struct CompDef {
    pub fields: SmolVec<Field>,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
}
```

## BindDef

```rust
pub struct BindDef(pub Ty);  // Newtype wrapper around Ty
```

## Field

```rust
pub struct Field(pub Spur, pub Ty);  // Named, typed field
```

## Param

```rust
pub struct Param(pub Spur, pub Ty);  // Named, typed parameter
```

## DeviceMethod

```rust
pub enum DeviceMethod {
    // Turnout
    TurnoutThrow, TurnoutClose,
    // Signal
    SignalRed, SignalGreen, SignalAmber,
    // Condition checks
    IsClosed, IsThrown, IsRed, IsGreen, IsAmber, IsActive,
    // Loco
    LocoForward, LocoReverse, LocoStop, LocoSetSpeed,
    LocoFunctionOn, LocoFunctionOff, LocoWait,
}
```

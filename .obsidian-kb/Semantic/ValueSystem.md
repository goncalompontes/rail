# Value System

**File:** `loco-core/src/semantic/ir/value.rs`

The `Value` enum represents compile-time-evaluable constants. It serves as the domain for [[Optimizer/ConstantFolding]] and [[Optimizer/Specialization]].

```mermaid
classDiagram
    class Value {
        Int(i64)
        Float(f64)
        Bool(bool)
        String(Spur)
        Char(char)
        Composite(Id~CompDef~, fields)
        Proc(Id~ProcDef~)
        Device(Id~DeviceDef~)
        UnallocatedPin
    }

    class Foldability {
        Int: foldable
        Float: foldable
        Bool: foldable
        String: foldable
        Char: foldable
        Composite: foldable if contents foldable
        Proc: preserved (identity)
        Device: preserved (identity)
        UnallocatedPin: replaced by allocator
    }

    Value ..> Foldability
```

## Value Enum

```rust
pub enum Value {
    Int(i64),
    Bool(bool),
    Float(f64),
    String(Spur),
    Char(char),
    Unit,
    Proc(Id<ProcDef>),                    // First-class proc reference
    Composite { def: Id<CompDef>, fields: SmolVec<(Spur, Value)> },
    Device { def: Id<DeviceDef>, fields: SmolVec<(Spur, Value)> },
    UnallocatedPin,                        // Sentinel: replaced during allocation
}
```

### Key Properties

- `UnallocatedPin` is a sentinel value placed during HIR construction for device `pin` fields. It is replaced with `Const(Value::Int(vpin_number))` during [[HardwareAllocation]].
- `Composite` and `Device` values can be nested (fields may themselves be composites).
- String values are interned via [[StringInterner]].

## IntrinsicCall

See [[Semantic/IntrinsicCall]] for the full enum (18 variants covering turnout, signal, sensor, and loco operations).

## Constant Folding Domain

The constant folding pass operates over these `Value` variants:

| Value Variant | Foldable? | Notes |
|---|---|---|
| `Int(i64)` | Yes | Pure constant |
| `Bool(bool)` | Yes | Pure constant |
| `Float(f64)` | Yes | Pure constant |
| `String(Spur)` | Yes | Pure constant |
| `Char(char)` | Yes | Pure constant |
| `Unit` | Yes | Pure constant |
| `Proc(id)` | Yes | Procedure reference |
| `Composite{...}` | Yes | All fields must be constant |
| `Device{...}` | **No** | Preserved — must survive for allocation |
| `UnallocatedPin` | No | Must survive for allocation |

# IntrinsicCall

**File:** `loco-core/src/semantic/ir/value.rs`

`IntrinsicCall` is an enum representing built-in device operations that map directly to EXRAIL commands. These are the bridge between [[TypeSystem#DeviceMethod|DeviceMethod]] and [[EXRAIL#Supported Statements]].

## Enum

```rust
pub enum IntrinsicCall {
    // Turnout control
    TurnoutThrow(Id<BindDef>),
    TurnoutClose(Id<BindDef>),

    // Signal aspect control
    SignalRed(Id<BindDef>),
    SignalGreen(Id<BindDef>),
    SignalAmber(Id<BindDef>),

    // Condition checks (used in if-position)
    IsClosed(Id<BindDef>),
    IsThrown(Id<BindDef>),
    IsRed(Id<BindDef>),
    IsGreen(Id<BindDef>),
    IsAmber(Id<BindDef>),
    IsActive(Id<BindDef>),

    // Loco control
    LocoForward { loco: Id<BindDef>, speed: Id<HirExpr> },
    LocoReverse { loco: Id<BindDef>, speed: Id<HirExpr> },
    LocoStop(Id<BindDef>),
    LocoSetSpeed { loco: Id<BindDef>, speed: Id<HirExpr> },
    LocoFunctionOn { loco: Id<BindDef>, func: Id<HirExpr> },
    LocoFunctionOff { loco: Id<BindDef>, func: Id<HirExpr> },
    LocoWait(Id<BindDef>),
}
```

## Properties

1. Each variant wraps one or more `Id<BindDef>` — resolved binding IDs from [[NameResolution]]
2. Loco variants additionally carry `Id<HirExpr>` for speed/function arguments
3. All variants are **conservatively preserved** by [[DeadCodeElimination]] (never eliminated)

## Construction

Created during [[HirBuilder]] when a device method call is encountered. The method name is matched against [[TypeSystem#DeviceMethod|DeviceMethod]] variants and converted to the corresponding `IntrinsicCall`.

```mermaid
flowchart LR
    subgraph HIR["IntrinsicCall (HIR)"]
        tt["TurnoutThrow"]
        tc["TurnoutClose"]
        sr["SignalRed"]
        sg["SignalGreen"]
        sa["SignalAmber"]
        lf["LocoForward { loco, speed }"]
        ls["LocoStop"]
        cond["IsClosed / IsThrown / IsRed /<br/>IsGreen / IsAmber / IsActive"]
    end

    subgraph EXRAIL["ExrailStmt (EXRAIL IR)"]
        ex_tt["TURNOUT(id, THROW)"]
        ex_tc["TURNOUT(id, CLOSE)"]
        ex_sr["SIGNAL(id, RED)"]
        ex_sg["SIGNAL(id, GREEN)"]
        ex_sa["SIGNAL(id, AMBER)"]
        ex_lf["LOCO(id).FWD(speed)<br/>⛔ NOT valid EXRAIL"]
        ex_ls["LOCO(id).STOP()<br/>⛔ NOT valid EXRAIL"]
        ex_cond["IF(CLOSED/THROWN/RED/...(id))"]
    end

    tt --> ex_tt
    tc --> ex_tc
    sr --> ex_sr
    sg --> ex_sg
    sa --> ex_sa
    lf --> ex_lf
    ls --> ex_ls
    cond --> ex_cond

    style ex_lf fill:#e74c3c,color:#fff
    style ex_ls fill:#e74c3c,color:#fff
```

## Consumption

Consumed during [[Codegen/Lowering]] (Pass 1). Each `IntrinsicCall` variant maps to one or more [[EXRAIL#Supported Statements|ExrailStmt]] commands:

| IntrinsicCall | EXRAIL Output |
|---|---|
| `TurnoutThrow(bind)` | `TURNOUT(id, THROW)` |
| `TurnoutClose(bind)` | `TURNOUT(id, CLOSE)` |
| `SignalRed(bind)` | `SIGNAL(id, RED)` |
| `SignalGreen(bind)` | `SIGNAL(id, GREEN)` |
| `SignalAmber(bind)` | `SIGNAL(id, AMBER)` |
| `IsClosed/IsThrown/...` | `IF(CLOSED/THROWN/RED/... (id))` |
| `LocoForward { loco, speed }` | `LOCO(id).FWD(speed)` (CURRENTLY BROKEN — fabricated dot-syntax, not valid EXRAIL) |
| `LocoStop(bind)` | `LOCO(id).STOP()` (CURRENTLY BROKEN) |

**Note:** The implicit-loco `LocoCommand` variant of `ExrailStmt` (which would render to correct `FWD(speed)` / `STOP`) is **never constructed** by any code path — dead code. All loco commands go through the broken explicit-loco path.

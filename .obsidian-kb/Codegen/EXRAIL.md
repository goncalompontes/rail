# EXRAIL IR

**File:** `loco-core/src/codegen/ir.rs`

The EXRAIL IR represents the target language program as a Rust enum tree before rendering to C++.

```mermaid
classDiagram
    class ExrailProgram {
        definitions: Vec~ExrailDefinition~
        sequences: Vec~ExrailSequence~
        events: Vec~ExrailEvent~
    }

    class ExrailDefinition {
        Turnout(id, kind, vpin)
        Signal(id, kind, vpin)
        Sensor(id, vpin)
        Loco(id, address, name)
        Roster(id, name, funcmap)
    }

    class ExrailSequence {
        id: u16
        name: Spur
        stmts: Vec~ExrailStmt~
        event: Option~EventTrigger~
    }

    class ExrailStmt {
        Turnout(id, THROW/CLOSE)
        Signal(id, RED/GREEN/AMBER)
        LocoCommand(id, FWD/REV/STOP)
        Wait(delay_ms)
        WaitSensor(id)
        Goto(target) / Call(seq_id)
        Launch(seq_id) / Fork(seq_id)
        Done
    }

    class EventTrigger {
        OnChange / OnButton / OnClose / OnThrow
        OnRed / OnAmber / OnGreen
        OnSensor / OnActivate / OnDeactivate
        OnTime(minutes) / OnClockTime(hour, minute)
    }

    ExrailProgram --> ExrailDefinition
    ExrailProgram --> ExrailSequence
    ExrailSequence --> ExrailStmt
    ExrailSequence --> EventTrigger
```

## ExrailProgram

```rust
pub struct ExrailProgram {
    pub items: Vec<ExrailItem>,
}
```

## ExrailItem

```rust
pub enum ExrailItem {
    Definition(ExrailDefinition),   // Device definitions (TURNOUT, SENSOR, ...)
    Sequence(ExrailSequence),        // SEQUENCE block
    EventHandler(EventTrigger),      // ON* event handler
    Hal(HalDeclaration),             // HAL pin declarations
    HalIgnoreDefaults,               // Ignore default HAL config
}
```

## ExrailDefinition

Device type definitions:

```rust
pub enum ExrailDefinition {
    Turnout { id: TurnoutId, pin_throw: VPin, pin_close: VPin },
    PinTurnout { id: TurnoutId, pin: VPin },
    ServoTurnout { id: TurnoutId, pin: VPin },
    VirtualTurnout { id: TurnoutId },
    Signal { id: SignalId, pin: VPin },
    DccSignal { id: SignalId, addr: DccAddress, subaddr: DccSubaddr },
    ServoSignal { id: SignalId, pin: VPin },
    Sensor { id: SensorId, pin: VPin },
    Roster { id: LocoId, address: DccAddress, name: Spur },
    DccTurntable { id: TurntableId, ... },
    ExtTurntable { ... },
    AddTurntablePosition { ... },
}
```

## ExrailSequence

```rust
pub enum ExrailSequence {
    Sequence { id: SequenceId, block: ExrailBlock },
    Route { id: RouteId, desc: String, block: ExrailBlock },
    Automation { id: SequenceId, desc: String, block: ExrailBlock },
}
```

## ExrailStmt (18+ command families)

```rust
pub enum ExrailStmt {
    Turnout(TurnoutCommand),
    Signal(SignalCommand),
    Loco(LocoCommand),
    ExplicitLoco(...),
    Function(...),
    RemoteLoco(...),
    Pin(PinCommand),
    Timing(TimingCommand),
    Wait(...),
    ControlFlow(ControlFlowCommand),  // CALL, START, DONE, FOLLOW, etc.
    TrackPower(...),
    BlockManagement(...),
    Stash(...),
    Route(...),
    Consist(...),
    Output(...),
    Dcc(...),
    Sound(...),
    Lcc(...),
    If { condition: IfCondition, then_block: ExrailBlock, else_block: Option<ExrailBlock> },
}
```

## IfCondition (22+ variants)

```rust
pub enum IfCondition {
    Active(DeviceRef), NotActive(DeviceRef),
    Closed(DeviceRef), Thrown(DeviceRef),
    Red(DeviceRef), Amber(DeviceRef), Green(DeviceRef),
    Gte(DeviceRef, u16), Lt(DeviceRef, u16),
    Random(RandomPct),
    Timeout(DelayMs),
    Reserved(BlockId),
    Loco(LocoRef),
    Stash(StashRef), StashedHere(StashRef),
    BitmapAll(BlockId, u8), BitmapAny(BlockId, u8),
    RouteActive(RouteId), RouteInactive(RouteId), RouteHidden(RouteId), RouteDisabled(RouteId),
    TtPosition(TurntableId, u8),
    All(Vec<IfCondition>), Any(Vec<IfCondition>),
}
```

## EventTrigger (20+ variants)

```rust
pub enum EventTrigger {
    OnChange(DeviceRef), OnButton(DeviceRef),
    OnClose(DeviceRef), OnThrow(DeviceRef),
    OnRed(DeviceRef), OnAmber(DeviceRef), OnGreen(DeviceRef),
    OnSensor(SensorId), OnActivate(SensorId), OnDeactivate(SensorId),
    OnTime(DelayMs), OnClockTime(Hour, Minute),
    // ...
}
```

**Note:** `EventTrigger::OnTime` and `OnClockTime` have their argument shapes swapped relative to real EXRAIL — `ONTIME` takes one argument (minute of day), `ONCLOCKTIME` takes two (hours, minutes). See [[KnownIssues]].

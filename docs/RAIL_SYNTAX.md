# Rail Language Syntax Reference

Based on `semantics.md` from the memory vault.

## File Structure

A `.rail` file is a module. Top-level items are processed in order. No `layout { }` wrapper.

```
import signals
import turnouts::{TurnoutPair, CrossingGate}

pin signal_red = 22
pin sensor_a = A0
sig = Signal(22, 23, 24)
turnout = PinTurnout(1, 22, "main turnout")
sensor = Sensor(A0)

proc flash(count: Int) -> () {
    loop {
        signal.red()
        delay(500)
        signal.green()
        delay(500)
    }
}

startup {
    signal.green()
}
```

## Declarations

### Import
```
import path
import path::{Symbol1, Symbol2}
```

### Pin declaration
```
pin name = number
pin name = A0  // analog pin
```

### Device instantiation
```
name = Type(args...)
sig = Signal(red_pin, amber_pin, green_pin)
turnout = PinTurnout(id, pin, "description")
sensor = Sensor(pin)
servo = Servo(pin, pos1, pos2, profile)
tt = DccTurntable(id, home_angle, "desc")
```

### Let binding
```
let name = expr
let const name = value  // compile-time constant
```

### Proc definition
```
pub proc name(params) -> ReturnType { body }
proc name(params) { body }  // returns unit
proc name() -> Int { 42 }
```

### Composite definition
```
composite TypeName {
    field1: Type1
    field2: Type2
    actor { ... }
}
```

### Actor (state machine)
```
actor Name {
    for loco(addr)  // optional loco binding
    state Idle
    state Warning
    state Crossing
    start state Idle
}
state Name {
    on event => Target do { actions }
    on_timeout(ms) => Target
}
```

### Startup block
```
startup {
    // boot-time initialization
}
```

## Expressions

### Method calls (on device instances)
```
signal.red()          → RED(pin)
signal.amber()       → AMBER(pin)
signal.green()       → GREEN(pin)
turnout.throw()      → THROW(id)
turnout.close()      → CLOSE(id)
sensor.wait_until_active()  → AT(vpin)
servo.set(position)  → SERVO(vpin, position)
flag.set()           → SET(flag_vpin)
flag.clear()         → RESET(flag_vpin)
```

### Free functions
```
delay(ms)            → DELAY(ms)
```

### Property access (in conditions only)
```
sensor.active        → IF(vpin)
turnout.thrown       → IF(id)
```

### Literals
```
123         — integer
true/false  — boolean
"text"      — string
```

## EXRAIL Output Structure

```cpp
#include "EXRAIL.h"

// ===== Device Declarations =====
ALIAS(SIGNAL_RED, 22)
ALIAS(SIGNAL_AMBER, 23)
SIGNAL(SIGNAL_RED, SIGNAL_AMBER, SIGNAL_GREEN)

// ===== Init Sequence =====
SEQUENCE(init)
  AUTOSTART
  GREEN(SIGNAL_GREEN)
DONE
```

## MVP Scope (implemented)
- File-scope program with `startup { }` block
- Primitive device types: Signal, Turnout, Sensor, Servo
- Device instantiation via constructors
- Method calls on devices map to EXRAIL commands
- Free function `delay(ms)` maps to `DELAY(ms)`
- Import declarations

## Deferred from MVP
- `composite` nesting
- `actor` state machine codegen
- `layout` block with device instantiation tree
- Inter-actor communication (bitmap flags)
- `loco` bindings
- Timer semantics
- Property access in conditions

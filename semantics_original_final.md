---
title: Rail Semantics and EXRAIL Mapping
tags: [language, semantics, compiler, backend]
aliases: [semantics, exrail-mapping]
---

## 1. Overview

Rail source programs are compiled entirely at compile time. Every construct is monomorphized per instantiation — there are no runtime values, no dynamic dispatch, no runtime type information. The compiler outputs a single EXRAIL header file (`myAutomation.h`) for upload to the EX-CommandStation.

---

## 2. Program Structure — Module Semantics

### Import

```
import signals
import turnouts::{TurnoutPair, CrossingGate}
```

Each `.rail` file is a module. `import` merges the exported symbols of another module into the current scope. The compiler resolves imports at compile time, producing a fully resolved symbol table before codegen.

- Path resolution: relative to a source root (e.g. `src/`).
- `pub` on a declaration makes it visible to importers.
- Without `pub`, the declaration is private to its module.

**EXRAIL mapping**: Imports are purely a compile-time concept. No EXRAIL output is generated from imports — they only affect name resolution.

---

### Layout

```
layout MyLayout { ... }
```

The `layout` block is the program entrypoint. Exactly one `layout` per program. It is the root of the instantiation tree — every device and actor is instantiated here (directly or transitively through composites).

**EXRAIL mapping**: The layout block generates the outermost structure of `myAutomation.h`:

- Pin declarations → `ALIAS(name, pin_number)` for physical pin references.
- Device instantiations → device declaration commands (e.g. `PIN_TURNOUT`, `SIGNAL`, etc.) placed before the `EXRAIL` marker.
- Actor instantiations → `ON*` handlers + init `SEQUENCE` (one-shot at boot).
- Automation blocks → `AUTOMATION(id, "desc")` blocks.
- Top-level sequential code → placed in an implicit `AUTOMATION(0)` or `SEQUENCE(0)` that runs at startup and loops.

The layout block itself has no runtime representation — it is the wiring specification that determines what EXRAIL code is generated.

---

## 3. Pin Declarations

```
pin signal_red = 22
pin sensor_a   = A0
```

Binds a name to a physical or virtual pin number. The pin number must be an integer literal (compile-time constant). Analog pins use the Arduino convention (`A0`, `A1`, etc.), which are also compile-time constants.

**EXRAIL mapping**:

```
ALIAS(SIGNAL_RED, 22)
ALIAS(SENSOR_A, A0)
```

The alias name is derived from the Rail name (uppercased). Aliases are used in all subsequent device declarations and instructions.

---

## 4. Primitive Device Types — Semantics

Primitive types are known to the compiler. Each has a fixed set of methods and a fixed EXRAIL mapping. User code cannot define new primitives.

### 4.1 Pin

```
pin_name = Pin(pin_number)
```

Creates a reference to a physical/virtual pin. `Pin` on its own is rarely instantiated directly — it's implicitly used via other device constructors.

**EXRAIL mapping**: No codegen; the pin number or its alias is used inline.

### 4.2 Sensor

```
entry_sensor = Sensor(pin)
entry_sensor = Sensor(pin, mode)    // mode: PullUp, PullDown, None
```

A digital input. `mode` is optional (defaults to `None`). The sensor reads from the specified vpin.

**Methods**:
- `sensor.active` — read state (property, not a method call in the source — compiles to `IF(vpin)` / `IFNOT(vpin)` in condition context).
- `sensor.wait_until_active()` — blocking wait → `AT(vpin)`.
- `sensor.wait_until_inactive()` — blocking wait → `AT(-vpin)` or `SENSOROFF(vpin)`.
- `sensor.on_active { ... }` — event handler registration (only valid inside actor state block's event position — see Transition semantics).

**EXRAIL mapping**:

| Source | EXRAIL |
|--------|--------|
| `Sensor(pin)` | *(no codegen — pin number tracked)* |
| `s.active` (in IF) | `IF(pin)` |
| `!s.active` (in IF) | `IFNOT(pin)` |
| `s.wait_until_active()` | `AT(pin)` |
| `s.wait_until_inactive()` | `SENSOROFF(pin)` |

### 4.3 Turnout

```
turnout = PinTurnout(id, pin, "desc")
turnout = DccTurnout(id, addr, subaddr, "desc")
turnout = ServoTurnout(id, pin, thrown_angle, closed_angle, profile, "desc")
```

**Methods**:
- `turnout.throw()` → `THROW(id)`
- `turnout.close()` → `CLOSE(id)`
- `turnout.toggle()` → `TOGGLE_TURNOUT(id)`
- `turnout.thrown` (property) → `IFTHROWN(id)` / `IFCLOSED(id)`

**EXRAIL mapping**:

| Source | EXRAIL |
|--------|--------|
| `PinTurnout(id, pin, "desc")` | `PIN_TURNOUT(id, pin, "desc")` |
| `DccTurnout(id, addr, subaddr, "desc")` | `TURNOUT(id, addr, subaddr, "desc")` |
| `ServoTurnout(id, pin, thrown, closed, profile, "desc")` | `SERVO_TURNOUT(id, pin, thrown, closed, profile, "desc")` |
| `t.throw()` | `THROW(id)` |
| `t.close()` | `CLOSE(id)` |
| `t.toggle()` | `TOGGLE_TURNOUT(id)` |
| `t.thrown` (in condition) | `IFTHROWN(id)` |

### 4.4 Signal

```
sig = Signal(red_pin, amber_pin, green_pin)
sig = DccSignal(id, addr, subaddr)
sig = ServoSignal(pin, red_angle, amber_angle, green_angle)
```

**Methods**:
- `sig.red()` → `RED(signal_id)`
- `sig.amber()` → `AMBER(signal_id)`
- `sig.green()` → `GREEN(signal_id)`
- `sig.aspect(n)` → `ASPECT(addr, n)` (DCC signals only)

**EXRAIL mapping**:

| Source | EXRAIL |
|--------|--------|
| `Signal(r, a, g)` | `SIGNAL(r, a, g)` |
| `DccSignal(id, addr, subaddr)` | `DCC_SIGNAL(id, addr, subaddr)` |
| `ServoSignal(pin, r, a, g)` | `SERVO_SIGNAL(pin, r, a, g)` |
| `s.red()` | `RED(id)` — `id` = red pin for pin signal, declared id for DCC signal |
| `s.amber()` | `AMBER(id)` |
| `s.green()` | `GREEN(id)` |

The signal ID for SET/RED/AMBER/GREEN commands is:
- For `Signal(pin, pin, pin)`: the red pin number (or its alias) is the signal ID.
- For `DccSignal(id, addr, subaddr)`: the `id` parameter is the signal ID.
- For `ServoSignal(pin, ...)`: the `pin` is the signal ID.

### 4.5 Servo

```
servo = Servo(pin, pos1, pos2, profile)
```

**Methods**:
- `servo.set(position)` → `SERVO(vpin, position, profile)`
- `servo.move(position, duration)` → `SERVO2(vpin, position, duration)`

**EXRAIL mapping**:

| Source | EXRAIL |
|--------|--------|
| `Servo(pin, p1, p2, profile)` | `CONFIGURE_SERVO(pin, p1, p2, profile)` |
| `s.set(position)` | `SERVO(pin, position, profile)` |
| `s.move(pos, duration)` | `SERVO2(pin, pos, duration)` |

### 4.6 Turntable

```
tt = DccTurntable(id, home_angle, "desc")
tt = ExTurntable(pin, home_angle, "desc")
```

**Methods**:
- `tt.rotate(position, activity)` → `ROTATE(id, position, activity)`
- `tt.move(steps, activity)` → `MOVETT(id, steps, activity)`
- `tt.wait_until_done()` → `WAITFORTT(id)`

**EXRAIL mapping**: Straightforward 1:1 mapping as shown above.

---

## 5. Loco Binding — Semantics

The `for loco(...)` clause binds a locomotive to an actor or automation. It is a compile-time directive that determines how loco commands are dispatched.

### Fixed Loco

```
for loco(9999)
```

The actor is permanently bound to DCC address 9999. Every loco command within the actor's transitions (`speed()`, `fwd()`, `fon()`, etc.) dispatches to this address.

**EXRAIL mapping**:

```
SETLOCO(9999)
```

Placed at the top of the generated `SEQUENCE` block, before the state machine loop. Subsequent `FWD(n)` / `REV(n)` / `FON(n)` commands implicitly target loco 9999.

### Automation Loco

```
for loco(automation)
```

The loco is provided at runtime by the throttle when the automation is started (DCC-EX throttle handoff). Only valid inside `automation` blocks inside `layout`.

**EXRAIL mapping**:

The containing block becomes an `AUTOMATION(id, "desc")` instead of a `SEQUENCE(id)`. The loco is implicit — EXRAIL's `AUTOMATION` type already receives a loco from the throttle.

---

## 6. Actor — State Machine Semantics

### 6.1 Definition

```
actor CrossingGate {
    for loco(9999)
    state Idle
    state Warning
    state Crossing
    ...
}
```

An actor is a named state machine type. It is **not** executable on its own — it must be instantiated in a `layout` block. Each instantiation produces a monomorphized copy.

### 6.2 State

```
state Idle
state Warning { on_timeout(5000) => Crossing }
```

Declares a state in the state machine. The optional `on_timeout(ms) => Target` declares an automatic transition when the state has been active for `ms` milliseconds without any other transition firing.

**EXRAIL mapping**: Each state is assigned a bit position in the state vpin. State N has value `1 << N`. The state is stored in a single vpin as a bitmap integer:

```
// vpin STATE_vpin holds the bitmap state integer
// BITMAP_SET(STATE_vpin, IDLE) to enter idle
// IFBITMAP_ALL(STATE_vpin, IDLE) to check state
```

### 6.3 Transition

```
state Idle {
    on sensor_in.active => Warning do {
        signal.red()
        gate.set(90)
        bell.fon(1)
    }
}
```

A transition has three parts:
1. **Event**: a path expression that evaluates to a condition (e.g. `sensor_in.active`, `timer.expired`).
2. **Target state**: the state to transition to (`=> Warning`).
3. **Actions**: optional block of instructions to execute on transition (`do { ... }`).

**Semantics**: When the actor is in the source state AND the event condition becomes true, the state machine:
1. Executes the action block.
2. Transitions to the target state.
3. In the next loop iteration, the new state's transitions are evaluated.

**EXRAIL mapping** — each actor instantiation compiles to:
1. An **init sequence** (one-shot at boot) for state + loco setup.
2. One **ON* handler per unique event source**, each guarded by `RESERVE`/`FREE` lock. Verified commands: `BITMAP_SET`, `IFBITMAP_ALL`, `RESERVE`, `FREE`, `ONSENSOR`, `ONTHROW`, `ONRED`, etc. (official EXRAIL docs at `dcc-ex.com`).

```
(* Global lock token — one token for all actors, 1..255 range *)
ALIAS(LOCK_TOKEN, 255)

(* vpin allocation *)
ALIAS(CROSSING_STATE, 200)       (* state bitmap vpin *)
ALIAS(CROSSING_IDLE, 1)          (* state 0 → bit 0 *)
ALIAS(CROSSING_WARNING, 2)       (* state 1 → bit 1 *)
ALIAS(CROSSING_CROSSING, 4)      (* state 2 → bit 2 *)

(* Initialization: runs once at boot *)
SEQUENCE(crossing_init)
  AUTOSTART
  SETLOCO(9999)                        (* for loco(fixed_addr) *)
  BITMAP_SET(CROSSING_STATE, IDLE)    (* initial state *)
DONE

(* Event: sensor_in.active → source states: Idle *)
ONSENSOR(SENSOR_A)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_IDLE)
    BITMAP_SET(CROSSING_STATE, CROSSING_WARNING)
    RED(SIGNAL_RED)
    SERVO(GATE_SERVO, 90, MEDIUM)
    FON(9999, 1)
  ENDIF
  FREE(LOCK_TOKEN)

(* Event: sensor_out.active → source states: Warning, Crossing *)
ONSENSOR(SENSOR_B)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_WARNING)
    BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
    SERVO(GATE_SERVO, 0, MEDIUM)
    GREEN(SIGNAL_GREEN)
    FOFF(9999, 1)
  ENDIF
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_CROSSING)
    BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
    SERVO(GATE_SERVO, 0, MEDIUM)
    FOFF(9999, 1)
  ENDIF
  FREE(LOCK_TOKEN)
```

Key details:
- `RESERVE`/`FREE` uses a single global lock token shared by all actors on the layout. Since each handler runs in microseconds (a few IF/ENDIF/SET), contention is negligible.
- Loco commands use explicit address (`FON(9999, 1)`) since ON* handlers don't share a `SETLOCO` context.
- Each ON* handler groups all states where that event source triggers a transition. Within a handler, `IFBITMAP_ALL` checks are evaluated sequentially — after the first match updates `BITMAP_SET`, subsequent guards see the new state and skip.
- For `for loco(automation)`, the runtime loco address is unknown at compile time, so this binding type is deferred from MVP.

**State timeout** (`on_timeout`) is deferred from MVP — no clean edge-triggered mapping exists. `ATTIMEOUT`+`IFTIMEOUT` would require a polling context.

### 6.4 Event Conditions

The event expression in `on EventExpr =>` compiles to the IF condition in EXRAIL:

| EventExpr | EXRAIL Condition |
|-----------|-----------------|
| `sensor.active` | `IF(vpin)` |
| `not sensor.active` / `sensor.inactive` | `IFNOT(vpin)` |
| `turnout.thrown` | `IFTHROWN(id)` |
| `turnout.closed` | `IFCLOSED(id)` |
| `sig.red` / `sig.aspect == Red` | `IFRED(id)` |
| `sig.amber` / `sig.aspect == Amber` | `IFAMBER(id)` |
| `sig.green` / `sig.aspect == Green` | `IFGREEN(id)` |
| `timer.expired` | `IFTIMEOUT` |
| `sensor.wait_until_active()` (blocking) | `AT(vpin)` — blocks within action |
| `cond1 and cond2` | `IF_ALL(...)` |
| `cond1 or cond2` | `IF_ANY(...)` |

### 6.5 Actions

Actions inside `do { }` are sequential EXRAIL instructions. They may include:

- Method calls on devices: `signal.red()` → `RED(pin)`
- Blocking calls: `sensor.wait_until_active()` → `AT(vpin)`
- Timers: `timer.start(5000)` → sets up for `ATTIMEOUT`
- Nested conditionals (future): `if (cond) { ... }`

### 6.6 Design Decision: Edge-Triggered Dispatch with Lock

The compilation target uses **edge-triggered** dispatch: one `ON*` handler per unique event source, all serialized via `RESERVE`/`FREE` lock. Each handler only executes when its event fires — no polling overhead.

This inverts the traditional EXRAIL approach (one `SEQUENCE` + `FOLLOW` polling loop per actor). The motivation:

| Concern | Polling (SEQUENCE+FOLLOW) | Edge-triggered (ON* + lock) |
|---------|--------------------------|------------------------------|
| CPU per actor | Always loops, even when idle | Zero when idle |
| Race safety | Natural (one execution context) | Explicit lock via RESERVE/FREE |
| Determinism | Deterministic (ordered by sequence position) | Event-dispatch order (but lock serializes) |
| Codegen complexity | One block per actor | One handler per event source per actor |
| Diagnostic trace | Simple (follow the sequence) | Harder (events interleave) |

The `RESERVE`/`FREE` lock covers the entire critical section — guard check, state transition, and actions. A single global lock token (shared by all actors on the layout) prevents a second handler from reading stale state when the first handler yields between `IFBITMAP_ALL` and `BITMAP_SET`. Since each handler runs in microseconds, contention is negligible.

For `for loco(automation)`, the runtime loco address is only available inside `AUTOMATION` blocks — these use a separate SEQUENCE-based dispatch (see §8).

---

## 7. Composite — Composition Semantics

```
composite LevelCrossing {
    signal: Signal
    gate: Servo
    sensor_in: Sensor
    sensor_out: Sensor

    actor {
        ...
    }
}
```

A `composite` is a structural grouping. It declares required device parameters (typed) and contains internal actors or nested composites.

**Semantics**:
- A `composite` is purely a compile-time abstraction — it has no runtime representation.
- Instantiation is syntactic flattening: the compiler substitutes the parameters and expands the body at the instantiation site.
- This is analogous to C++ templates or Rust generics without type parameters — purely structural.

**EXRAIL mapping**: Composites do not generate any EXRAIL output directly. They are expanded during monomorphization. The contained actor definitions generate `ON*` handlers + init `SEQUENCE`; the device parameters resolve to the concrete device declarations provided at the instantiation site.

---

## 8. Automation Blocks

```
automation Shuttle {
    for loco(automation)
    state Moving
    state Waiting
    ...
}
```

An `automation` block is syntactically like an actor but:
- It appears directly inside `layout` (not as a standalone definition).
- It supports `for loco(automation)` to accept runtime loco handoff.
- Since the loco address is unknown at compile time, ON* handlers cannot use explicit loco addresses. Instead, automation blocks compile to `AUTOMATION(id, "desc")` with a **polling dispatch** (SEQUENCE+FOLLOW-style), where `SETLOCO` provides the implicit loco context.

**EXRAIL mapping (deferred)**: Loco handoff is deferred from MVP. For MVP, automation blocks compile to `SEQUENCE(id)` using the same ON* dispatch as actors, but without loco commands (the user omits `for loco`). The `AUTOMATION(id, "desc")` entry point and throttle handoff will be added when loco support is re-enabled.

## 9. Free Functions

```
fn flash(signal: Signal, count: Int) {
    var i = 0
    while (i < count) {
        signal.red()
        delay(500)
        signal.green()
        delay(500)
        i = i + 1
    }
}
```

Free functions are monomorphized per call site. Each call site with distinct concrete device arguments produces a unique inline expansion.

**Semantics**:
- Parameters are always device instances or compile-time literals.
- The function body is expanded inline at each call site during monomorphization.
- No call stack, no function pointers, no recursion.

**EXRAIL mapping**: Functions do not generate EXRAIL blocks. They are inlined at each call site during codegen.

---

## 10. Methods

```
impl CrossingGate {
    fn reset() {
        signal.green()
        gate.set(0)
    }
}
```

Methods on actor/composite types are sugar for functions whose first parameter is implicit (`self`). They are also monomorphized and inlined.

**EXRAIL mapping**: Same as free functions — inlined at call sites.

---

## 11. Expressions — Semantics

### 11.1 Method Calls

```
signal.red()
sensor.wait_until_active()
```

Method calls on device instances map to EXRAIL commands as described in section 4. The compiler knows the type of each name and emits the corresponding EXRAIL command with the correct ID/pin parameters.

### 11.2 Property Access

```
sensor.active    → read sensor state
turnout.thrown   → read turnout state
```

Property accesses are only valid in conditional contexts (transition events, `if` conditions). They map to EXRAIL `IF(...)` conditions.

### 11.3 Logical Operators

```
cond1 and cond2   → IF_ALL(vpin_list...)
cond1 or cond2    → IF_ANY(vpin_list...)
```

### 11.4 Comparison

```
speed == 50       → IFGTE / IFLT as needed
count > 3         → (if on bitmap) IFBITMAP comparison
```

Comparisons are limited to compile-time or bitmap values. They map to `IFGTE(vpin, value)`, `IFLT(vpin, value)`, or `IFBITMAP_*` commands.

### 11.5 Arithmetic

```
count + 1
count - 1
```

Arithmetic is limited to bitmap increment/decrement on vpin-backed counters.

```
BITMAP_INC(counter_vpin)   for count + 1
BITMAP_DEC(counter_vpin)   for count - 1
```

---

## 12. Compilation Pipeline — Detailed

### Phase 1: Lexing

Source text → tokens via Logos. Keywords are reserved (see grammar). Identifiers, literals, and punctuation are tokenized.

### Phase 2: Parsing

Tokens → AST via Chumsky parser combinators. AST nodes are arena-allocated in a Bumpalo arena for lifetime management. The AST is generic (`Ast<S>` where `S` is span type).

### Phase 3: Name Resolution

Walk the AST to build:
- Module symbol table (imports, exports).
- Scope chains for each block.
- Resolve all `PathExpr` to their declarations.

Produces a resolved AST where every name points to its definition.

### Phase 4: Type Checking

Verify:
- Device types match method calls (e.g., `Signal` has `.red()`, `Turnout` does not).
- Event expressions are valid conditions (boolean-typed).
- Loco binding is consistent (`for loco(automation)` only in automation blocks).
- Field inits in actor instantiation match the composite/actor parameter types.

### Phase 5: Monomorphization

For each actor/composite instantiation in the layout tree:
- Assign a unique integer ID.
- Assign vpin ranges for state encoding, timers, and inter-actor flags.
- For each state: assign state ID (integer).
- Expand composites by substituting parameters.

Produces an IR where every abstract type is replaced with concrete IDs and vpins.

### Phase 6: Codegen

The IR is walked to produce EXRAIL text:

1. **Preamble**: `#include "EXRAIL.h"` + device declarations (turnouts, signals, etc.).
2. **Body**: For each actor instantiation, emit `ON*` handlers + init `SEQUENCE` (with `AUTOSTART`).
3. **Automations**: Emit `AUTOMATION(id, "desc")` blocks for automation sections.

### Phase 7: Output

Single `myAutomation.h` file, plus an optional pin assignment table (human-readable).

---

## 13. Pin Assignment Strategy

### Physical Pins

Assigned explicitly by the user in `layout`:

```
pin signal_red = 22
```

The compiler uses the literal value (or its `ALIAS`) directly.

### Virtual Pins (State Encoding)

Auto-assigned starting from a configurable base (default 200, the start of the EXRAIL software-only vpin range):

```
Actor instance 1 (CrossingGate):
  state_bitmap_vpin = 200
  flag_sensor_latched = 201
  timer_vpin = 202

Actor instance 2 (Shuttle):
  state_bitmap_vpin = 203
  timer_vpin = 204
```

Each actor instance also needs vpins for:
- State bitmap: 1 vpin for the bitmap state integer.
- Timer vpin: 1 vpin (for `ATTIMEOUT` mechanism, deferred).
- Inter-actor flags: variable, depending on `pub`/`exported` events.

The global lock token (single for the entire layout) uses one entry in the slot 0..255 range:

### Assignment Output

The compiler prints a table:

```
Pin Assignment Table
====================
Physical:
  SIGNAL_RED      → pin 22
  SIGNAL_AMBER    → pin 23
  SIGNAL_GREEN    → pin 24
  GATE_SERVO      → pin 9
  SENSOR_A        → pin A0
  SENSOR_B        → pin A1

Virtual (auto-assigned):
  LOCK_TOKEN      → token 255 (global, used by all actors)
  crossing.STATE  → vpin 200 (bitmap, 3 states)
  crossing.TIMER  → vpin 202
  shuttle.STATE   → vpin 203 (bitmap, 2 states)
  shuttle.TIMER   → vpin 204
```

---

## 14. Inter-Actor Communication

Actors on the same layout communicate via shared vpin flags.

### Sending

In actor A's transition actions:

```
flag_vpin.set()    → SET(flag_vpin)
```

### Receiving

In actor B's transition event:

```
on flag_vpin.active  →    IF(flag_vpin)
```

The flag vpin must be declared in `layout` and passed to both actors:

```
layout MyLayout {
    crossing_done = BitmapFlag()

    crossing = CrossingGate {
        ...
        done_flag: crossing_done,    // crossing SETs this
    }

    next_section = NextSection {
        ...
        proceed_flag: crossing_done,  // next_section polls this
    }
}
```

**EXRAIL mapping**:

- `BitmapFlag()` → allocates a software-only vpin (no SET/RESET from hardware).
- `flag.set()` → `SET(vpin)`
- `flag.reset()` → `RESET(vpin)`
- `flag.active` (in condition) → `IF(vpin)`

---

## 15. Timer Semantics

### State Timeout

```
state Warning { on_timeout(5000) => Crossing }
```

**Deferred from MVP**: `on_timeout` requires `ATTIMEOUT`+`IFTIMEOUT` which needs a polling execution context. In the ON* edge-triggered approach, no natural `ONTIMEOUT` handler exists. When re-enabled, each actor with `on_timeout` would get a lightweight polling `SEQUENCE` that checks `IFBITMAP_ALL(state, timed_state)` + `IFTIMEOUT` + `BITMAP_SET(state, target)`.

### Explicit Timer (Deferred)

```
timer.start(5000)
```

`DONE(ms)` does not exist in EXRAIL — `DONE` only terminates the current task. `DELAY(ms)` exists as a non-blocking pause, but in the ON* handler approach, delaying while holding the global lock blocks all other state machines on the layout.

**Resolution (deferred from MVP)**: Actions that require delays should be split across multiple states. For example, a 5-second wait becomes two states: the first transitions immediately to a "waiting" state, and `on_timeout(5000) => Next` fires after the timeout via `ATTIMEOUT`+`IFTIMEOUT` in a polling context.

For MVP, transition actions are allowed only if they are instantaneous (method calls, SET/RESET). The compiler errors on blocking actions with a suggestion to split states.

For a state timeout (automatic transition), use `ATTIMEOUT` + `IFTIMEOUT` which is the proper polling mechanism.

---

## 16. State Encoding

State is stored as a bitmap in a single vpin using `BITMAP_SET` / `IFBITMAP_ALL`. Each state is assigned a unique bit position (Hamming-style encoding):

```
state 0 (IDLE)    → value 1  (bit 0, mask 0x01)
state 1 (WARNING) → value 2  (bit 1, mask 0x02)
state 2 (CROSSING)→ value 4  (bit 2, mask 0x04)
```

ALIAS values for readability:

```
ALIAS(CROSSING_STATE, 200)
ALIAS(CROSSING_IDLE, 1)
ALIAS(CROSSING_WARNING, 2)
ALIAS(CROSSING_CROSSING, 4)
```

Transition:
```
BITMAP_SET(CROSSING_STATE, CROSSING_WARNING)
```

State check:
```
IFBITMAP_ALL(CROSSING_STATE, CROSSING_WARNING)
```

The initial vpin value at boot is 0, which matches no state — handlers simply skip until `BITMAP_SET(state, initial_state)` runs in the init sequence.

One-hot encoding (per-state vpins) is not compatible with the `RESERVE`/`FREE` lock approach — the lock protects a single state vpin, but one-hot needs multiple vpins written atomically.

---

## 17. EXRAIL Output Structure

The generated `myAutomation.h` follows this structure:

```cpp
#include "EXRAIL.h"

// ===== Device Declarations (from layout) =====
ALIAS(SIGNAL_RED, 22)
ALIAS(SIGNAL_AMBER, 23)
ALIAS(SIGNAL_GREEN, 24)
ALIAS(GATE_SERVO, 9)
ALIAS(SENSOR_A, A0)
ALIAS(SENSOR_B, A1)

// ===== Global lock =====
ALIAS(LOCK_TOKEN, 255)

// ===== Actor: crossing (fixed loco 9999) =====
ALIAS(CROSSING_STATE, 200)
ALIAS(CROSSING_IDLE, 1)
ALIAS(CROSSING_WARNING, 2)
ALIAS(CROSSING_CROSSING, 4)

SIGNAL(SIGNAL_RED, SIGNAL_AMBER, SIGNAL_GREEN)
CONFIGURE_SERVO(GATE_SERVO, 0, 90, MEDIUM)

// -- init: runs once at boot --
SEQUENCE(crossing_init)
  AUTOSTART
  SETLOCO(9999)
  BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
DONE

// -- event: sensor_in.active --
ONSENSOR(SENSOR_A)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_IDLE)
    BITMAP_SET(CROSSING_STATE, CROSSING_WARNING)
    RED(SIGNAL_RED)
    SERVO(GATE_SERVO, 90, MEDIUM)
    FON(9999, 1)
  ENDIF
  FREE(LOCK_TOKEN)

// -- event: sensor_out.active --
ONSENSOR(SENSOR_B)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_WARNING)
    BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
    SERVO(GATE_SERVO, 0, MEDIUM)
    GREEN(SIGNAL_GREEN)
    FOFF(9999, 1)
  ENDIF
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_CROSSING)
    BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
    SERVO(GATE_SERVO, 0, MEDIUM)
    FOFF(9999, 1)
  ENDIF
  FREE(LOCK_TOKEN)
```

---

## 18. Compile-Time Error Detection

| Error | Phase | Description |
|-------|-------|-------------|
| Multiple layouts | Name resolution | Only one `layout` block per program |
| Unresolved name | Name resolution | `import` path not found, or name not in scope |
| Type mismatch | Type checking | Method called on wrong device type |
| Invalid event expr | Type checking | Event expression doesn't evaluate to boolean |
| Missing loco binding | Type checking | Actor uses loco commands but has no `for loco` |
| automation loco in actor | Type checking | `for loco(automation)` only valid inside `layout` `automation` block |
| Pin number conflict | Monomorphization | Two device declarations use the same physical pin |
| Vpin overflow | Monomorphization | Auto-assigned vpins exceed available range |
| State name conflict | Name resolution | Duplicate state names within an actor |
| Target state not found | Name resolution | `=> TargetState` references undeclared state |
| Cyclic composite | Monomorphization | Composite contains itself (directly or transitively) |

---

## 19. MVP Scope

See [[mvp]] for the full implementation specification. The MVP compiler implements:

1. **Layout block** with:
   - Pin declarations.
   - Device instantiations (Sensor, Signal, Turnout, Servo).
   - Actor instantiations with fixed loco binding.
   - Automation blocks (no loco binding for MVP).

2. **Actor** with:
   - `for loco(fixed_addr)`.
   - `state` declarations.
   - `on Event => Target do { actions }` transitions.
   - Event conditions: `sensor.active`, `turnout.thrown`, `sig.red`/`amber`/`green`.
   - Actions: method calls on devices only (no blocking ops).

3. **Dispatch**: ON* handlers (edge-triggered) + init SEQUENCE + global RESERVE/FREE lock. State encoding via bit-position values (1, 2, 4, 8...) with `IFBITMAP_ALL`/`BITMAP_SET`.

4. **Primitive device types**: Sensor, Signal, Turnout, Servo, Loco (with method subset: `fwd`, `rev`, `stop`, `fon`, `foff`, `momentum`).

5. **Composite** with parameter expansion.

6. **Free functions** with monomorphization.

### Deferred from MVP

- `Composite` nesting.
- `Impl` blocks.
- Turntable device type.
- `LocoFunction` device type.
- Loco binding in composites / automation loco handoff.
- Bitmap flag inter-actor communication.
- State timeout (`on_timeout`).
- Blocking actions in transitions (`timer.start()`, `sensor.wait_until_active()`, `DELAY`).
- Logical operators (`and`/`or`).
- Comparison expressions.
- Bitmap arithmetic.
- `if`/`else` conditional expressions (reserved for future).
- Display/serial/communication commands.
- `CALL`/`RETURN`.
- `RANDOM_FOLLOW`/`RANDOM_CALL`.
- Sound/playback.
- Programming commands.
- Exotic types (NeopixelSignal, DccSignal, DccTurnout — MVP supports basic PinTurnout, Signal by pins, ServoTurnout).

# Rail Semantics

**Target:** EXRAIL for DCC-EX CommandStation  
**Domain:** Model railroad automation  
**Version:** MVP (session ses_12a920c7affeo2pwRuS0XVUn2Y)

---

## 1. Overview

Rail is a keyword-rich ML-lite domain-specific language that compiles to EXRAIL bytecode for the DCC-EX CommandStation ecosystem. It targets the model railroad automation domain: controlling turnouts, signals, sensors, servos, and locomotives through event-driven actor state machines and structural device compositions.

**Key properties:**
- **Actors** are event-driven state machines with ON* handler dispatch
- **Composites** are compile-time structural groupings with parameter expansion
- **Everything is monomorphized** per instantiation — no runtime values or dynamic dispatch
- **Eager evaluation** — correct default for imperative control logic
- **Three namespaces** (type, value, state) prevent ambiguity
- **Multi-error compilation pipeline** — collect all errors per stage

---

## 2. Actor Definition

Actors are the core abstraction. Each actor is an event-driven state machine defined with the `actor` keyword, parameterized by typed parameters (device references), and containing state blocks with conditional transitions.

```rail
actor Name(params) {
    state SourceState
        on event => TargetState   do { actions() }
}
```

### 2.1 State Blocks

Each state has one or more guarded transitions. A state block begins with `state <name>` followed by indented `on` lines:

```rail
actor CrossingGate(s: Sensor, sig: Signal, gate: Servo) {
    state Open
        on s.active   => Warning   do { sig.red(); gate.lower() }

    state Warning
        on after 3s   => Active

    state Active
        on s.inactive => Clearing

    state Clearing
        on after 2s   => Open   do { gate.raise(); sig.green() }
}
```

### 2.2 Transition Syntax

```
state <CurrentState>
    on <event> => <TargetState> [do { <actions> }]
```

- Each `on` line is one conditional transition: `State × Event → Actions, State'`
- The target state comes first, actions after the `do` block
- Actions are optional (empty transitions are valid)
- Multiple `on` lines under one state represent multiple possible exits
- The `do` block contains EXRAIL commands (RED, GREEN, THROW, SERVO, etc.)

### 2.3 Actor Validation Rules

- Each state must have at least one transition
- States with a single unconditional transition use `on true => Target`
- Exactly one `start` state per actor (the initial state after init)
- Actors are ONLY valid inside `composite` definitions
- No separate `entry`/`exit` blocks — the transition action covers everything

### 2.4 Actor Example with Loco

```rail
actor Shuttle(a: Sensor, b: Sensor) {
    state WaitA
        on after random(10s, 20s) => ToB   do { loco.fwd(50) }

    state ToB
        on b.active   => WaitB   do { loco.stop() }

    state WaitB
        on after 15s  => ToA   do { loco.rev(30) }

    state ToA
        on a.active   => WaitA   do { loco.stop() }
}
```

---

## 3. State Encoding

Actor state is encoded as a bitmap integer in a single virtual pin (vpin). This gives log2(N) vpins per N-state machine.

### 3.1 Bit-Position Encoding

States use powers of two, NOT sequential integers. This is required because `IFBITMAP_ALL(vpin, mask)` checks `(value & mask) == mask`. With state 0 (sequential), `IFBITMAP_ALL(vpin, 0)` is always true because `(any_value & 0) == 0`.

```rail
// Correct: powers of two
IDLE     = 1    // binary 0001
WARNING  = 2    // binary 0010
CROSSING = 4    // binary 0100
CLEARING = 8    // binary 1000
```

An uninitialized vpin has value 0, which matches no state. This is safe: handlers skip naturally before init runs.

### 3.2 EXRAIL Encoding

```exrail
// State vpin: V200
ALIAS(STATE_VPIN, 200)

// State values
ALIAS(ST_IDLE,     1)
ALIAS(ST_WARNING,  2)
ALIAS(ST_ACTIVE,   4)
ALIAS(ST_CLEARING, 8)
```

---

## 4. Lock Model

### 4.1 Global RESERVE/FREE Token

A single global lock token protects all state transitions across the entire layout. This prevents race conditions when two ON* handlers fire near-simultaneously and both attempt to read-check-write the same state vpin.

```exrail
ALIAS(LOCK_TOKEN, 255)
```

### 4.2 Lock Scope

The lock covers the ENTIRE handler body — from before the state guard check through to after all actions:

```exrail
ONSENSOR(sensor_pin)
    RESERVE(LOCK_TOKEN)
    IFBITMAP_ALL(STATE_VPIN, ST_IDLE)
        BITMAP_SET(STATE_VPIN, ST_WARNING)
        RED(signal_pin)
        SERVO(gate_pin, 90)
    ENDIF
    FREE(LOCK_TOKEN)
DONE
```

This prevents the interleaving scenario:
- Handler A: `IFBITMAP_ALL` → true → [yield] → `BITMAP_SET`
- Handler B: [yield] → `IFBITMAP_ALL` → true → `BITMAP_SET` (overwrites!)

With RESERVE, the lock serializes access: Handler B blocks at `RESERVE` until Handler A completes and calls `FREE`.

### 4.3 Blocking Actions and the Lock

Blocking actions inside handlers (`AT(sensor)`, `DONE` conditions) would hold the lock for their entire duration. This is undesirable, so blocking actions inside ON* handlers are **deferred from MVP**. Multi-step sequences must be split into intermediate states.

### 4.4 Cooperative Execution

EXRAIL uses cooperative multitasking: one instruction per handler per main loop cycle. With the global lock:

1. `RESERVE` blocks if another handler holds the lock (backpressure)
2. Inside the locked region, execution is atomic (no yields between check and write)
3. `FREE` releases the lock for the next handler

---

## 5. EXRAIL Mapping

### 5.1 Compilation Strategy

Each actor compiles to:
1. **AUTOSTART SEQUENCE**: Initializes the state vpin to the start state
2. **ON\* handlers**: Edge-triggered handlers for each unique event source
3. **IFBITMAP_ALL guards**: Check the current state before transitioning
4. **BITMAP_SET**: Transition to the target state
5. **RESERVE/FREE**: Global lock around the critical section
6. **Actions**: EXRAIL commands executed after the transition

### 5.2 Init Sequence

```exrail
AUTOSTART
SEQUENCE(init_crossinggate)
    BITMAP_SET(STATE_VPIN, ST_OPEN)      // start state
DONE
```

The init sequence runs once at boot. Until it runs, STATE_VPIN is 0, which matches no state, so all handlers skip naturally.

### 5.3 Event Handler Pattern

Each unique event source gets one ON* handler. Inside the handler, IFBITMAP_ALL dispatching by current state:

```exrail
// s.active → Warning, do { sig.red(); gate.lower() }
ONSENSOR(sensor_pin)
    RESERVE(LOCK_TOKEN)
    IFBITMAP_ALL(STATE_VPIN, ST_OPEN)
        BITMAP_SET(STATE_VPIN, ST_WARNING)
        RED(signal_pin)
        SERVO(gate_pin, 90)
    ENDIF
    FREE(LOCK_TOKEN)
DONE
```

A single ON* handler can dispatch multiple source-state → target-state transitions. Each is a separate `IFBITMAP_ALL` block, evaluated sequentially inside the locked region.

### 5.4 Complete Example

**Rail source:**
```rail
composite CrossingGate {
    sensor: Sensor
    signal: Signal
    gate: Servo

    actor Ctrl {
        state Open
            on sensor.active => Warning do { signal.red(); gate.lower() }

        state Warning
            on after 3s => Active

        state Active
            on sensor.inactive => Clearing

        state Clearing
            on after 2s => Open do { gate.raise(); signal.green() }
    }
}
```

**Generated EXRAIL:**
```exrail
// ── Resource Allocation ──
// Sensor:      pin 12 (physical)
// Signal:      pins 14(R), 15(A), 16(G)
// Gate servo:  vpin 50 (SERVO_TURNOUT)
// State vpin:  V200 (bitmap)
// Lock token:  255

// Device declarations
SIGNAL(14, 15, 16)
SERVO_TURNOUT(10, 50, 90, 0, MEDIUM, "Crossing Gate")

// Init
AUTOSTART
SEQUENCE(init_crossing_ctrl)
    BITMAP_SET(V200, 1)    // IDLE
DONE

// sensor.active → Warning
ONSENSOR(12)
    RESERVE(255)
    IFBITMAP_ALL(V200, 1)          // IDLE
        BITMAP_SET(V200, 2)        // WARNING
        RED(14)
        SERVO(50, 90)
    ENDIF
    FREE(255)
DONE

// sensor.inactive → Clearing
ONSENSOR(12)
    RESERVE(255)
    IFBITMAP_ALL(V200, 4)          // ACTIVE
        BITMAP_SET(V200, 8)        // CLEARING
    ENDIF
    FREE(255)
DONE
```

### 5.5 Timeout Transitions (`on after 3s`)

Timeouts are **deferred from MVP** because EXRAIL has no relative-delay callback. The `on after <duration>` syntax is reserved in the grammar but produces a compile-time error.

### 5.6 Event Condition Mapping

| Rail condition | EXRAIL output | Notes |
|---|---|---|
| `sensor.active` | `IS_SENSOR(pin)` | Physical sensor active |
| `sensor.inactive` | `!IS_SENSOR(pin)` | Physical sensor inactive |
| `after Nms` | `DELAY(N)` → polling loop | Deferred (blocking) |
| `turnout.thrown` | `IS_THROWN(id)` | Turnout state check |
| `turnout.closed` | `IS_CLOSED(id)` | Turnout state check |
| `signal.red` | `IS_RED(id)` | Signal aspect check |
| `signal.green` | `IS_GREEN(id)` | Signal aspect check |

---

## 6. Stdlib Types

### 6.1 Built-in Primitive Types

| Type | EXRAIL mapping | Description |
|---|---|---|
| `Pin` | Physical pin or vpin | Hardware or virtual output |
| `Sensor` | IS_SENSOR(pin) / ONACTIVATE | Physical input sensor |
| `Turnout` | THROW/CLOSE/IS_THROWN/IS_CLOSED | DCC or servo turnout |
| `Signal` | RED/GREEN/AMBER + IS_* checks | LED or DCC signal |
| `Servo` | SERVOMOVE(vpin, position, profile) | Continuous or positional servo |
| `Loco` | SETLOCO + FWD/REV/SPEED/STOP | Locomotive binding |

### 6.2 Method-to-EXRAIL Tables

**Pin:**
| Method | EXRAIL |
|---|---|
| `pin.set()` | `SET(vpin)` |
| `pin.reset()` | `RESET(vpin)` |
| `pin.pulse(ms)` | `SET(vpin)` → `DELAY(ms)` → `RESET(vpin)` |

**Sensor:**
| Method | EXRAIL |
|---|---|
| `sensor.active` (condition) | `IS_SENSOR(pin)` |

**Turnout:**
| Method | EXRAIL |
|---|---|
| `turnout.throw()` | `THROW(id)` |
| `turnout.close()` | `CLOSE(id)` |
| `turnout.thrown` (condition) | `IS_THROWN(id)` |
| `turnout.closed` (condition) | `IS_CLOSED(id)` |

**Signal:**
| Method | EXRAIL |
|---|---|
| `signal.red()` | `RED(id)` |
| `signal.green()` | `GREEN(id)` |
| `signal.amber()` | `AMBER(id)` |
| `signal.red` (condition) | `IS_RED(id)` |
| `signal.green` (condition) | `IS_GREEN(id)` |
| `signal.amber` (condition) | `IS_AMBER(id)` |

**Servo:**
| Method | EXRAIL |
|---|---|
| `servo.move(pos, profile)` | `SERVOMOVE(vpin, pos, profile)` |

**Loco:**
| Method | EXRAIL (SETLOCO mode) | EXRAIL (AUTOMATION mode) |
|---|---|---|
| `loco.fwd(speed)` | `SETLOCO(addr)` → `FWD(speed)` | `FWD(speed)` (loco already set) |
| `loco.rev(speed)` | `SETLOCO(addr)` → `REV(speed)` | `REV(speed)` |
| `loco.speed(n)` | `SETLOCO(addr)` → `SPEED(n)` | `SPEED(n)` |
| `loco.stop()` | `SETLOCO(addr)` → `STOP` | `STOP` |
| `loco.fon(n)` | `SETLOCO(addr)` → `FON(n)` | `FON(n)` |
| `loco.off()` | `SETLOCO(addr)` → `OFF` | `OFF` |

---

## 7. Loco Binding

Loco binding is special: the locomotive is a runtime entity (address), not a compile-time parameter. Two binding modes exist:

### 7.1 Fixed Address (`for loco(addr)`)

```rail
layout MyLayout {
    let crossing = CrossingGate(Sensor, Signal, Servo)
    actor Shuttle(sA, sB) for loco(3)
}
```

Compiles to `SEQUENCE` + `SETLOCO(addr)` before each loco command. The loco address is baked at compile time.

### 7.2 Automation Handoff (`for loco(automation)`)

```rail
layout MyLayout {
    automation Shuttle(sA, sB)
}
```

Compiles to `AUTOMATION(name, "desc")`. The loco is assigned at runtime via throttle handoff. Inside the handler, loco commands emit without `SETLOCO` (the command station already knows which loco is bound).

### 7.3 Loco in Actor State

The `loco` identifier is implicitly available inside actor states when bound via `for loco(...)`. It is NOT a typed parameter — it is declared at the binding site:

```rail
actor Shuttle(a: Sensor, b: Sensor) {
    // loco is available as an implicit binding
    state WaitA
        on after random(10s, 20s) => ToB   do { loco.fwd(50) }
    ...
}
```

---

## 8. Composites

Composites are compile-time structural groupings. They have zero runtime overhead — fields expand to parameters, member actors monomorphize per instance.

### 8.1 Definition

```rail
composite Name {
    field1: Type1
    field2: Type2

    pub proc method() { ... }

    actor ActorName {
        state S on E => T do { actions() }
    }
}
```

### 8.2 Fields

Fields are typed identifiers that become constructor parameters. They are implicitly in scope for member procs and actor states:

```rail
composite CrossingGate {
    sensor: Sensor
    signal: Signal
    gate: Servo

    actor Ctrl {
        state Open
            on sensor.active => Warning   do { signal.red(); gate.lower() }
    }
}
```

### 8.3 Member Items

Composites can contain:
- **Member procedures** — monomorphized functions with access to fields
- **Actor definitions** — state machines scoped to the composite

### 8.4 Monomorphization

Each `new` instantiation of a composite creates a unique monomorphized copy with its own pin/vpin assignments. The EXRAIL output has separate `SEQUENCE` IDs, separate `ALIAS` values, and separate event handler registrations per instance.

---

## 9. Function/Method Compilation

### 9.1 Free Functions

```rail
pub proc myFunc(x: Int, y: Int) -> Int {
    x + y
}
```

### 9.2 Intrinsic Functions

Intrinsics are procedures annotated with `#[intrinsic(Name)]` that map directly to EXRAIL instructions:

```rail
#[intrinsic(Throw)] pub proc throw(id: Int) { }
#[intrinsic(Red)]   pub proc red(id: Int)   { }
#[intrinsic(Set)]   pub proc set(id: Int)   { }
```

The `#[intrinsic]` annotation is detected at compile time. The body is empty — codegen emits the corresponding EXRAIL instruction.

### 9.3 Monomorphization

All function calls are resolved at compile time. Each call site generates a specialized inline copy:
- No call stack or frames at runtime
- All parameters are compile-time constants
- Return values are vpin state or void

---

## 10. Pin Assignment Strategy

### 10.1 Physical Pins

Physical pins are assigned explicitly in the layout by the user:

```rail
layout MyLayout {
    let sensor = Sensor  // compiler assigns next available physical pin
    let signal = Signal(pins: [12, 13, 14])  // explicit physical pins
    let gate = Servo(vpin: 50, profile: MEDIUM)
}
```

### 10.2 Virtual Pins

Virtual pins (vpins) for software-only state are auto-assigned starting from base 200, per the EX-CommandStation convention for software-only vpins:

```rail
// Auto-assigned state vpins
// Instance 1: V200 (state bitmap)
// Instance 2: V201 (state bitmap)
```

### 10.3 Pin Assignment Table

The compiler outputs a pin assignment table alongside the EXRAIL:

```
┌─────────────────┬──────────┬──────────────┐
│ Component       │ Pin/VPIN │ Type         │
├─────────────────┼──────────┼──────────────┤
│ sensor          │ 12       │ physical in  │
│ signal.red      │ 14       │ physical out │
│ signal.amber    │ 15       │ physical out │
│ signal.green    │ 16       │ physical out │
│ gate            │ 50       │ vpin (servo) │
│ ctrl.state      │ 200      │ vpin (bitmap)│
│ LOCK_TOKEN      │ 255      │ reserve ID   │
└─────────────────┴──────────┴──────────────┘
```

---

## 11. Inter-Actor Communication

Communication between actors uses shared flag vpins:

1. **Sender** sets a flag vpin via `BITMAP_SET` or `SET`
2. **Receiver** monitors via `ONCHANGE` handler with `IFBITMAP_ALL` guard

```rail
// Actor A sets flag
actor Sender {
    state Idle
        on sensor.active => Done do { flag.set() }
}

// Actor B monitors flag
actor Receiver {
    state Waiting
        on flag.active => Running do { turnout.throw() }
}
```

Inter-actor communication is **deferred from MVP** in its high-level syntax. The underlying mechanism (shared vpins, ONCHANGE handlers) works but the `flag` keyword and syntactic sugar are not yet implemented.

---

## 12. Module System

### 12.1 File as Module

Each `.rail` file is implicitly a module. The module path is derived from the file path.

### 12.2 Import Declaration

```rail
import path::to::module
import path::to::module::{Symbol1, Symbol2}
```

### 12.3 Visibility

- `pub` on a proc makes it visible to importing modules
- Without `pub`, items are module-private
- Actor states are always scoped to their actor — not importable

### 12.4 Reserved Keywords (17)

```
actor       and         composite   do          else
false       if          import      let         new
on          or          pin         proc        pub
start       state       true
```

---

## 13. Compilation Pipeline (6 Phases)

| Phase | Input | Output | Description |
|-------|-------|--------|-------------|
| **1. Lex** | Source text | Token stream | Tokenize into tokens with spans |
| **2. Parse** | Token stream | AST | Build abstract syntax tree |
| **3. Resolve** | AST | Resolved AST | Two-phase name resolution (type/value/state namespaces) |
| **4. Type-check** | Resolved AST | Typed AST | Verify type correctness |
| **5. Monomorphize** | Typed AST | Mono AST | Expand generics per instantiation, assign pins/vpins |
| **6. Codegen** | Mono AST | EXRAIL text | Emit EXRAIL bytecode |

**Multi-error pipeline:** All errors within a phase are collected and reported together. The pipeline advances only if the current phase succeeds entirely.

---

## 14. Error Categories (14)

The compiler detects errors in 14 categories, attributed to their originating phase:

| # | Category | Phase | Description |
|---|---|---|---|
| 1 | Syntax error | Parse | Malformed tokens, unexpected EOF |
| 2 | Reserved keyword misuse | Parse | Keyword in identifier position |
| 3 | Undefined name | Resolve | Reference to unknown symbol |
| 4 | Ambiguous name | Resolve | Name resolves to multiple definitions |
| 5 | Import error | Resolve | Module not found, symbol not exported |
| 6 | Cyclic dependency | Resolve | Module imports form a cycle |
| 7 | Type mismatch | Type-check | Expected type X, got Y |
| 8 | Arity error | Type-check | Wrong number of arguments |
| 9 | Actor validation | Type-check | Invalid state transitions, missing start state |
| 10 | Missing transition | Type-check | Source state has no valid exit |
| 11 | Pin conflict | Monomorphize | Duplicate pin assignment |
| 12 | Vpin overflow | Monomorphize | Out of virtual pin range |
| 13 | Intrinsic error | Codegen | Unknown intrinsic name |
| 14 | Deferred feature | Codegen | Used feature marked deferred (e.g., `on_timeout`) |

---

## 15. Design Decisions

### D-01: ON* Handler Dispatch over Polling
**Decision:** Actors compile to ON* handlers (ONSENSOR, ONBITMAP, ONCHANGE, etc.) rather than SEQUENCE+FOLLOW polling loops.
**Rationale:** Edge-triggered dispatch is asynchronous, has lower latency, and no per-cycle overhead. Handlers only fire on actual events. The polling model would waste CPU cycles re-evaluating all states every loop iteration.

### D-02: Global RESERVE/FREE Lock
**Decision:** A single global RESERVE/FREE token (255) protects all state transitions.
**Rationale:** Prevents race conditions when two ON* handlers fire near-simultaneously and both read-check-write the same state vpin. EXRAIL's cooperative multitasking yields between instructions — without the lock, a handler could read a state, yield, and have another handler transition the state before it writes.

### D-03: Bitmap Encoding with Powers of Two
**Decision:** States are encoded as powers of two (1, 2, 4, 8...) using BITMAP_SET/IFBITMAP_ALL in a single vpin.
**Rationale:** IFBITMAP_ALL(vpin, 0) is always true, so state 0 (sequential encoding) is impossible. Powers of two give log2(N) vpins per N-state machine. The uninitialized vpin value of 0 matches no state, providing safe boot behavior.

### D-04: Three Namespaces (type/value/state)
**Decision:** Types, values, and actor states live in separate namespaces.
**Rationale:** Prevents ambiguity. A state named `Red` in an actor and a variable named `red` can coexist without conflict.

### D-05: Actors Inside Composites Only
**Decision:** Actors are valid ONLY inside composite definitions.
**Rationale:** Actors need the composite's field parameters (pin assignments) to function. This also enforces a structural pattern where the device (composite) contains its behavior (actor).

### D-06: Monomorphization over Runtime Values
**Decision:** All constructs are monomorphized at compile time. No runtime values or dynamic dispatch.
**Rationale:** The target platform (DCC-EX) has no heap, no runtime, and extremely limited memory. Monomorphization eliminates overhead and guarantees bounded resource usage.

### D-07: Transition Actions Only (No entry/exit)
**Decision:** The action on the transition arrow (`do { ... }`) covers exit of the old state, entry of the new state, and side effects — all in one.
**Rationale:** A transition IS the exit of the old state and the entry of the new state. Separate entry/exit blocks would split the logic across multiple locations, making the state machine harder to reason about.

### D-08: Eager Evaluation
**Decision:** Rail uses eager (strict) evaluation.
**Rationale:** Correct default for the imperative model railroad domain where side effects (device control) are the primary purpose of expressions.

### D-09: Physical Pins Explicit, VPins Auto-Assigned
**Decision:** Physical pins are user-assigned in the layout. Virtual pins (state encoding, flags) are auto-assigned from base 200.
**Rationale:** Physical wiring is layout-dependent and must be user-specified. Virtual pins are compiler-internal and can be managed automatically.

### D-10: Deferred on_timeout and Blocking Actions
**Decision:** `on after Ns` (timeout transitions) and blocking actions (`AT`, `DONE` conditions) inside ON* handlers are deferred from MVP.
**Rationale:** EXRAIL has no relative-delay callback. DONE(ms) does not exist — only bare DONE. Blocking actions would hold the global lock for their duration, defeating concurrency. These require a polling fallback or a redesign.

---

## 16. MVP Scope

### 16.1 In Scope (MVP)

- Actor state machines with ON* dispatch and conditional transitions
- Bitmap state encoding (BITMAP_SET/IFBITMAP_ALL) with powers of two
- Global RESERVE/FREE lock
- Composite definitions with parameter fields
- Basic stdlib: Pin, Sensor, Turnout, Signal, Servo
- Loco with fixed address binding (`for loco(addr)` → SETLOCO)
- Module system with import/pub
- Free functions and methods (monomorphized inline)
- Intrinsic annotation (`#[intrinsic(Name)]`)
- Physical pin assignment in layout
- Virtual pin auto-assignment from base 200
- 6-phase compilation pipeline: Lex → Parse → Resolve → Type-check → Monomorphize → Codegen
- 14 error categories
- AUTOSTART init sequence per actor

### 16.2 Deferred from MVP

| Feature | Reason |
|---------|--------|
| `on after Ns` timeout transitions | EXRAIL has no relative-delay callback |
| Blocking actions (AT, DONE conditions) | Would hold the global lock for the entire duration |
| Inter-actor communication syntax | Underlying mechanism works (shared vpins) but `flag` syntax deferred |
| Automation loco handoff (`for loco(automation)`) | Requires AUTOMATION blocks — deferred until loco model is finalized |
| Nested composites | Composites inside composites — compile-time complexity |
| DCC signals | Requires DCC_SIGNAL declaration syntax |
| Turntables | Requires TT_ADDPOSITION, ROTATE commands |
| Timers (`timer.start()`, etc.) | No EXRAIL-native timer callback |
| `if`/`else` expressions | Grammar reserved, not yet compiled |
| `and`/`or` combinators in event conditions | IFBITMAP_ALL handles single-bit checks; compound conditions deferred |
| `automation` keyword | Loco handoff model not yet finalized |

---

## 17. Full EBNF Grammar

```
(* ── Top Level ── *)

Program       = { ProgramItem };
ProgramItem   = ImportDecl | ProcDef | CompositeDef | BindingDecl;

(* ── Imports ── *)

ImportDecl    = "import" PathIdent ["::{" Ident {"," Ident} "}"];

(* ── Procedures ── *)

ProcDef       = ["pub"] "proc" Ident "(" [Param {"," Param}] ")" ["->" Type] Block;
Param         = Ident ":" Type;

(* ── Composites ── *)

CompositeDef  = "composite" Ident "{" { CompositeItem } "}";
CompositeItem = CompositeField | ProcDef | ActorDef;
CompositeField= Ident ":" Type;

(* ── Actors ── *)

ActorDef      = "actor" Ident "(" [Param {"," Param}] ")" "{" { StateEntry } "}";
StateEntry    = "state" Ident Transitions;
Transitions   = Transition { Transition };
Transition    = "on" Expr "=>" Ident ["do" Block];

(* ── Bindings ── *)

BindingDecl   = "let" Ident "=" BindingValue;
BindingValue  = "const" Expr
              | "new" Type "(" [Expr {"," Expr}] ")"
              | "new" Type "{" FieldInit {"," FieldInit} "}";
FieldInit     = Ident ":" FieldValue;
FieldValue    = Ident | "new" Type "(" [Expr {"," Expr}] ")";

(* ── Blocks and Statements ── *)

Block         = "{" { Stmt } "}";
Stmt          = LetBinding | NestedBlock | ExprStmt;
LetBinding    = "let" Ident "=" Expr ";";
NestedBlock   = "{" { Stmt } "}";
ExprStmt      = Expr ";";

(* ── Expressions ── *)

Expr          = OrExpr;
OrExpr        = AndExpr { "or" AndExpr };
AndExpr       = ComparisonExpr { "and" ComparisonExpr };
ComparisonExpr= AddExpr { ("=="|"!="|"<"|">"|"<="|">=") AddExpr };
AddExpr       = UnaryExpr { ("+"|"-") UnaryExpr };
UnaryExpr     = {"not"|"-"} PostfixExpr;
PostfixExpr   = Atom { "." Ident | "." Ident "(" Args ")" | "(" Args ")" };
Atom          = Literal | PathExpr | "(" Expr ")" | Block;
Args          = [Expr {"," Expr}];

(* ── Primitives ── *)

Literal       = Int | "true" | "false";
PathExpr      = Ident {"::" Ident};
Type          = PathIdent;
PathIdent     = Ident {"::" Ident};

(* ── Lexical ── *)

Ident         = [a-zA-Z_][a-zA-Z0-9_]*;
Int           = [0-9]+;
Comment       = "//" { any-character-except-newline };
```

### Precedence Table

| Level | Assoc | Operators |
|-------|-------|-----------|
| 0 | left | `or` |
| 1 | left | `and` |
| 2 | left | `==` `!=` `<` `>` `<=` `>=` |
| 3 | left | `+` `-` |
| 4 | right | `not` `-` (unary) |
| 5 | — | `.ident` `.ident(args)` `(args)` (postfix) |

---

*This document describes the Rail language semantics as designed during session ses_12a920c7affeo2pwRuS0XVUn2Y (June 17, 2026). Features marked as "deferred" are excluded from the MVP. This is the first semantics document created for the Rail language, reflecting the ON* handler paradigm shift and bitmap state encoding approach.*

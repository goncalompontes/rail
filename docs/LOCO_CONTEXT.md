# Loco Context Design for Rail

> **Status**: Draft Proposal
> **Applies to**: Rail compiler (rail-core + railc)
> **Target**: EXRAIL bytecode for DCC-EX CommandStation

---

## 1. Core Idea: Loco as Ambient Context

A locomotive is **not** a binding on an actor — it is a **context** that flows through lexical scopes. Within a loco context, loco commands (`fwd`, `rev`, `stop`, `fon`, `foff`) are available implicitly, like `await` in a Rust async fn or `yield` in a Python generator.

### Design Principles

1. **Loco declaration** establishes a loco context for its enclosing scope (actor, automation, composite, state).
2. **Loco commands** inside a context compile to implicit EXRAIL (`FWD`, `STOP`) or explicit (`XFWD`, `SPEED`) depending on the *execution context*, not the syntax.
3. **Named locos** allow explicit addressing: `my_loco.fwd(50)` — no ambient context required.
4. **Functions** can declare `for loco` to require a loco context (checked at call sites).
5. **The compiler** chooses EXRAIL form per-block: SETLOCO + implicit in SEQUENCE/AUTOMATION, explicit address in ON* handlers.

### What Replaces `for loco(addr)`

| Old Syntax | New Syntax | Notes |
|------------|-----------|-------|
| `for loco(42)` | `loco 42` | Declares ambient loco in scope |
| `for loco(automation)` | `loco from throttle` | Runtime handoff loco |
| *(not supported)* | `loco engine = 42` | Named loco, also establishes ambient |
| *(not supported)* | `loco engine = from throttle` | Named automation loco |

---

## 2. Syntax

### 2.1 Loco Declaration

```
loco <addr>
loco <name> = <addr>
loco from throttle
loco <name> = from throttle
```

Where `<addr>` is a DCC address literal (integer) and `<name>` is an identifier.

Syntax alternatives considered and rejected:
- `for loco(42)` — too rigid, looks like a loop, no named form
- `with loco(42)` — reads like a resource acquisition
- `loco: 42` — conflicts with type annotations

### 2.2 Where Loco Can Be Declared

| Construct | Allowed? | Effect |
|-----------|----------|--------|
| `actor` body | Yes | Establishes loco context for all states |
| `automation` block | Yes (must be `from throttle`) | Establishes loco context |
| `state` body | Yes | Overrides outer loco for that state only |
| `composite` parameter list | Yes (abstract) | Establishes loco context for composite body |
| `fn` signature | No (uses `for loco` clause) | Declares requirement, not binding |
| `layout` | No | Must instantiate inside an actor |
| `route` body | Yes | Establishes loco context for the route |

### 2.3 The `for loco` Clause on Functions

```
fn <name>(<params>) for loco {
    // loco commands available here
}
```

The function body is monomorphized and inlined at each call site. The loco commands within are compiled according to the **caller's** execution context. The `for loco` clause is purely a constraint checked at call sites.

### 2.4 Route Declaration

```
route <name> for loco {
    // sequence of loco commands and actions
}
route <name>(<params>) for loco {
    // parameterized route
}
route "<description>" {
    // non-loco route (turnouts, signals only)
}
```

A `route` compiles to EXRAIL's `ROUTE(id, "desc")` — a named sequence visible to throttles. Routes with `for loco` require a loco binding (fixed or throttle). Routes without `for loco` are for pure turnout/signal sequences.

---

## 3. Compilation to EXRAIL

### 3.1 Two Codegen Strategies

The compiler chooses between two EXRAIL codegen strategies per block:

| Strategy | Execution Context | Used When | EXRAIL Output |
|----------|------------------|-----------|---------------|
| **Implicit** | SETLOCO available | AUTOMATION, route, init SEQUENCE | `SETLOCO(addr)` then `FWD(s)`, `FON(f)` etc. |
| **Explicit** | No SETLOCO | ON* handlers in actor events | `XFWD(addr, s)`, `XFON(addr, f)` etc. |

The compiler determines which strategy to use based on the enclosing construct:

| Rail Construct | EXRAIL Target | Codegen Strategy |
|---------------|---------------|-----------------|
| `actor` state transitions | ON* handlers | Explicit |
| `actor` init block | SEQUENCE (AUTOSTART) | Implicit |
| `automation` | AUTOMATION + SEQUENCE loop | Implicit |
| `route` | ROUTE | Implicit |
| Free function called from actor | Inlined in ON* handler | Explicit |
| Free function called from automation | Inlined in SEQUENCE | Implicit |

### 3.2 Fixed Loco in Actor

```rail
actor CrossingGate {
    loco 42

    state Idle
    state Warning

    state Idle {
        on sensor_in.active => Warning do {
            stop()
            fon(1)
        }
    }
}
```

Compiles to:

```cpp
// ===== Pin / ALIAS / device definitions =====
ALIAS(CROSSING_STATE, 200)
ALIAS(CROSSING_IDLE, 1)
ALIAS(CROSSING_WARNING, 2)
ALIAS(LOCK_TOKEN, 255)

// ===== Init SEQUENCE (implicit loco) =====
SEQUENCE(crossing_init)
  AUTOSTART
  SETLOCO(42)
  BITMAP_SET(CROSSING_STATE, CROSSING_IDLE)
DONE

// ===== Sensor handler (explicit loco) =====
ONSENSOR(SENSOR_A)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(CROSSING_STATE, CROSSING_IDLE)
    BITMAP_SET(CROSSING_STATE, CROSSING_WARNING)
    SPEED(42, 0)          // stop() → SPEED(addr, 0) in ON* handler
    XFON(42, 1)           // fon(1) → XFON(addr, func) in ON* handler
  ENDIF
  FREE(LOCK_TOKEN)
DONE
```

### 3.3 Named Loco in Actor with Explicit Addressing

```rail
actor TwoTrainShuttle {
    loco train_a = 1001
    loco train_b = 1002

    state Idle
    state Running

    state Idle {
        on button.go => Running do {
            train_a.fwd(50)
            train_b.fwd(30)
            train_a.fon(0)
        }
    }
}
```

Compiles to:

```cpp
// ===== Init SEQUENCE =====
SEQUENCE(shuttle_init)
  AUTOSTART
  SETLOCO(1001)           // first declared loco is "default" for init
  BITMAP_SET(SHUTTLE_STATE, SHUTTLE_IDLE)
DONE

// ===== Button handler (explicit loco commands) =====
ONBUTTON(GO_BUTTON)
  RESERVE(LOCK_TOKEN)
  IFBITMAP_ALL(SHUTTLE_STATE, SHUTTLE_IDLE)
    BITMAP_SET(SHUTTLE_STATE, SHUTTLE_RUNNING)
    XFWD(1001, 50)
    XFWD(1002, 30)
    XFON(1001, 0)
  ENDIF
  FREE(LOCK_TOKEN)
DONE
```

### 3.4 Automation Loco (Runtime Handoff)

```rail
automation Shuttle {
    loco from throttle

    state Moving
    state Waiting

    state Moving {
        on sensor_out.active => Waiting do {
            stop()
        }
    }

    state Waiting {
        on sensor_in.active => Moving do {
            delay(5000)
            fwd(40)
        }
    }
}
```

Compiles to:

```cpp
ALIAS(SHUTTLE_STATE, 203)
ALIAS(SHUTTLE_MOVING, 1)
ALIAS(SHUTTLE_WAITING, 2)

// ===== Automation entry =====
AUTOMATION(shuttle_id, "Shuttle")
  SETLOCO(...)          // loco provided by throttle
  BITMAP_SET(SHUTTLE_STATE, SHUTTLE_MOVING)
  FOLLOW(shuttle_loop)

// ===== Polling loop (implicit loco — SETLOCO is active) =====
SEQUENCE(shuttle_loop)
  IFBITMAP_ALL(SHUTTLE_STATE, SHUTTLE_MOVING)
    IF(SENSOR_OUT)
      BITMAP_SET(SHUTTLE_STATE, SHUTTLE_WAITING)
      STOP                   // implicit — SETLOCO active
    ENDIF
  ENDIF
  IFBITMAP_ALL(SHUTTLE_STATE, SHUTTLE_WAITING)
    IF(SENSOR_IN)
      BITMAP_SET(SHUTTLE_STATE, SHUTTLE_MOVING)
      DELAY(5000)
      FWD(40)               // implicit — SETLOCO active
    ENDIF
  ENDIF
  FOLLOW(shuttle_loop)
```

### 3.5 Route (Throttle-Visible Sequence)

```rail
route "Shuttle: Station A to B" for loco {
    fwd(50)
    sensor_a.wait_until_active()
    stop()
    delay(2000)
    rev(30)
    sensor_b.wait_until_active()
    stop()
}
```

Compiles to:

```cpp
ROUTE(route_shuttle, "Shuttle: Station A to B")
  SETLOCO(...)         // loco bound at compile time or from throttle context
  FWD(50)
  AT(SENSOR_A)
  STOP
  DELAY(2000)
  REV(30)
  AT(SENSOR_B)
  STOP
DONE
```

If the route appears inside an actor with a fixed loco, the loco is inherited:

```rail
actor Shuttle {
    loco 42

    route "Run to A" for loco {
        fwd(50)
        sensor_a.wait_until_active()
        stop()
    }
}
```

Compiles to:

```cpp
ROUTE(shuttle_run_to_a, "Run to A")
  SETLOCO(42)
  FWD(50)
  AT(SENSOR_A)
  STOP
DONE
```

### 3.6 Free Function with `for loco`

```rail
fn flash(times: Int) for loco {
    var i = 0
    while (i < times) {
        fon(0)
        delay(500)
        foff(0)
        delay(500)
        i = i + 1
    }
}
```

**Called from actor state transition (ON* handler)** — inlined with explicit loco:

```cpp
// Inside ONSENSOR handler:
  XFON(42, 0)
  DELAY(500)
  XFOFF(42, 0)
  DELAY(500)
```

**Called from automation (AUTOMATION)** — inlined with implicit loco:

```cpp
// Inside AUTOMATION SEQUENCE:
  FON(0)
  DELAY(500)
  FOFF(0)
  DELAY(500)
```

### 3.7 Composite with Abstract Loco Parameter

```rail
composite LevelCrossing(loco: Loco) {
    signal: Signal
    gate: Servo
    sensor_in: Sensor
    sensor_out: Sensor

    actor Controller {
        state Idle
        state Warning

        state Idle {
            on sensor_in.active => Warning do {
                signal.red()
                gate.set(90)
                stop()
                fon(1)
            }
        }

        state Warning {
            on sensor_out.active => Idle do {
                signal.green()
                gate.set(0)
                foff(1)
            }
        }
    }
}
```

Instantiation in layout:

```rail
layout MyLayout {
    crossing = LevelCrossing {
        loco: 42,
        signal: Signal(22, 23, 24),
        gate: Servo(9, 0, 90, Medium),
        sensor_in: Sensor(A0),
        sensor_out: Sensor(A1),
    }
}
```

At instantiation, the abstract loco parameter `42` is substituted into the composite — same as any other parameter. The loco context within `Controller` resolves to `42`, and the compiler generates explicit address commands in the ON* handlers.

---

## 4. Type Checking

### 4.1 Loco Type

```rust
enum LocoBinding {
    /// Fixed DCC address known at compile time
    Fixed(u16),
    /// Runtime handoff from throttle
    Throttle,
    /// Abstract parameter (to be bound at instantiation)
    Abstract(SymbolId),
}
```

### 4.2 Validation Rules

| Rule | Phase | Error |
|------|-------|-------|
| Implicit loco command outside loco context | Type check | `fwd` used outside loco context; add `loco` declaration to enclosing actor/automation |
| `loco from throttle` outside automation | Type check | `from throttle` only valid inside `automation` block |
| Ambiguous loco context (multiple ambient locos) | Name resolution | Multiple loco declarations in same scope; use named form |
| Abstract loco parameter unbound at instantiation | Monomorphization | Loco parameter `name` not bound in composite instantiation |
| `fn` with `for loco` called outside loco context | Type check | Function `name` requires loco context; call from within an actor/automation/route |
| Route without `for loco` using loco commands | Type check | Route has no loco binding but uses loco commands |
| DCC address out of range | Type check | Loco address must be 1-9999 |
| State-local loco override outside state | Parse | `loco` declaration only allowed in state body |

### 4.3 Loco Method Set

The `Loco` type has these methods (available on named loco references):

| Method | EXRAIL (implicit) | EXRAIL (explicit) |
|--------|-------------------|-------------------|
| `loc.fwd(speed)` | `FWD(speed)` | `XFWD(addr, speed)` |
| `loc.rev(speed)` | `REV(speed)` | `XREV(addr, speed)` |
| `loc.speed(speed)` | `SPEED(speed)` | *(not directly available — use fwd/rev)* |
| `loc.stop()` | `STOP` | `SPEED(addr, 0)` |
| `loc.estop()` | `ESTOP` | `SPEED(addr, 1)` |
| `loc.fon(func)` | `FON(func)` | `XFON(addr, func)` |
| `loc.foff(func)` | `FOFF(func)` | `XFOFF(addr, func)` |
| `loc.ftoggle(func)` | `FTOGGLE(func)` | `XFTOGGLE(addr, func)` |
| `loc.momentum(a, d)` | `MOMENTUM(a, d)` | `MOMENTUM(a, d)` *(cab form not available)* |
| `loc.speedup(n)` | `SPEEDUP(n)` | *(not available in explicit form)* |
| `loc.slowdown(n)` | `SLOWDOWN(n)` | *(not available in explicit form)* |

Some methods have no explicit address form in EXRAIL. The compiler must error if they are used in an explicit context.

### 4.4 Context Resolution Matrix

```
Context Type         │ Implicit Commands │ Explicit Methods │ for loco fn calls
─────────────────────┼───────────────────┼──────────────────┼─────────────────
Actor event handler  │ ❌                │ ✅               │ ✅ (inlines as explicit)
Actor init sequence  │ ✅                │ ✅               │ ✅ (inlines as implicit)
Automation           │ ✅                │ ✅               │ ✅ (inlines as implicit)
Route                │ ✅                │ ✅               │ ✅ (inlines as implicit)
Free fn (for loco)   │ ✅ (ambient)      │ ✅               │ ✅ (nested context)
No loco context      │ ❌                │ ✅               │ ❌
```

---

## 5. Name Resolution

### 5.1 Scope Chain for Loco Context

The name resolver maintains a **loco context stack** while walking the AST:

```
Enter actor/automation/state:
  If loco declaration found → push loco binding onto context stack

Enter function body with `for loco`:
  Push synthetic "ambient" binding (address unknown until monomorphization)

Resolve implicit loco command (fwd, stop, etc.):
  Walk context stack from top
  If ambient binding found → mark command as implicit, record binding
  If not found → error: "loco command outside loco context"

Resolve named loco method (my_loco.fwd()):
  Search scope chain for the name
  If found as loco binding → mark command as explicit, record binding
  If not found → normal name resolution (error if not in scope)

Exit scope:
  Pop context stack
```

### 5.2 Name Resolution for Named Locos

A named loco declaration (`loco engine = 42`) creates two scope entries:
1. A **value binding** `engine` of type `Loco` — allows `engine.fwd()` syntax
2. An **ambient loco entry** (if it's the first/only loco in the scope) — allows bare `fwd()`

Subsequent loco declarations in the same scope create value bindings but do NOT override the ambient entry. This prevents ambiguity:

```rail
actor MultiLoco {
    loco train_a = 1001   // ambient + value binding
    loco train_b = 1002   // value binding only

    state Moving {
        on sensor.active => Done do {
            fwd(50)       // OK — dispatches to train_a (ambient)
            train_b.fwd(30)  // OK — explicit
        }
    }
}
```

### 5.3 State-Level Override

A `loco` declaration inside a state body **shadows** the ambient loco for that state:

```rail
actor Shuttle {
    loco 42                // ambient for all states

    state Normal {
        on sensor.active => Done do {
            stop()         // dispatches to loco 42
        }
    }

    state Shunting {
        loco 100           // overrides for THIS state only
        on sensor.active => Done do {
            stop()         // dispatches to loco 100
        }
    }
}
```

### 5.4 Composite Parameter Resolution

When a composite takes `loco: Loco` as a parameter, the loco name is the parameter itself. At instantiation:

```rail
layout MyLayout {
    crossing = LevelCrossing {
        loco: 42,          // binds composite's loco parameter
        ...
    }
}
```

During monomorphization, the abstract loco binding is replaced with the concrete address (or throttle marker). Since composites are syntactic flattening, the replacement happens before codegen — the contained actor sees the concrete binding.

---

## 6. Integration with Existing Model

### 6.1 Actor

```
actor <name> {
    [loco <binding>]                 // optional — establishes loco context
    [state <name> { ... }]+         // at least one state
}
```

- Loco is optional: actors that don't control locos (e.g., crossing gate with signals only) omit it
- A loco declaration provides the ambient loco for all state transitions
- Actor state transitions compile to ON* handlers → explicit loco address form

### 6.2 Composite

```
composite <name>(<params>) {
    [loco: Loco,]                    // optional abstract loco parameter
    <field_declarations>
    <actor_instantiation>+
}
```

- A Loco parameter is first-class: it can be passed down to inner composites or actors
- The composite body has an ambient loco context (if the parameter exists)
- Must be bound to concrete at layout instantiation

### 6.3 Automation

```
automation <name> {
    loco from throttle               // required
    [state <name> { ... }]+
}
```

- Compiles to AUTOMATION + SEQUENCE polling loop
- Implicit loco command context (SETLOCO active)
- States use polling dispatch (IFBITMAP_ALL + FOLLOW), not ON* handlers

### 6.4 Route

```
route "<description>" [for loco] {
    <statements>
}
```

- Compiles to EXRAIL `ROUTE(id, "description")`
- With `for loco`: establishes loco context (implicit commands)
- Without `for loco`: turnout/signal sequence only
- Can appear standalone or inside an actor (inherits actor's loco)

### 6.5 Free Function

```
fn <name>(<params>) [for loco] {
    <statements>
}
```

- Without `for loco`: no loco commands allowed inside
- With `for loco`: body must be called from a loco context; inlined at call site

### 6.6 Summary of Codegen Rules

```
Rail construct    │ EXRAIL target     │ Dispatch model  │ Loco context    │ Loco codegen
──────────────────┼───────────────────┼─────────────────┼─────────────────┼─────────────
actor state       │ ON* handlers      │ Edge-triggered  │ Fixed only      │ Explicit (XFWD)
actor init        │ SEQUENCE+AUTOSTART│ One-shot        │ Fixed only      │ Implicit (FWD)
automation state  │ AUTOMATION+FOLLOW │ Polling         │ Throttle only   │ Implicit (FWD)
automation init   │ AUTOMATION header │ Entry point     │ Throttle        │ Implicit (FWD)
route             │ ROUTE+FOLLOW?     │ Polling         │ Fixed/throttle  │ Implicit (FWD)
free fn (for loco)│ Inlined           │ Depends on call │ Caller's        │ Per caller
```

---

## 7. Examples

### 7.1 Yard Shuttle with Two Stations

```rail
actor YardShuttle {
    loco 42

    state MovingToA
    state LoadingAtA
    state MovingToB
    state UnloadingAtB

    state MovingToA {
        on sensor_a.active => LoadingAtA do {
            stop()
            foff(3)         // motor sound off
            delay(10000)    // load
            fon(3)          // motor sound on
        }
    }

    state LoadingAtA {
        on timer.expired => MovingToB do {
            fwd(40)
        }
    }

    state MovingToB {
        on sensor_b.active => UnloadingAtB do {
            stop()
            foff(3)
            delay(8000)     // unload
            rev(40)         // reverse direction
        }
    }

    state UnloadingAtB {
        on timer.expired => MovingToA do {
            fon(3)
            rev(40)
        }
    }
}
```

### 7.2 Automation with Runtime Loco Handoff

```rail
automation ManualShuttle {
    loco from throttle

    state Waiting
    state Running

    state Waiting {
        on button.start => Running do {
            fwd(50)
        }
    }

    state Running {
        on sensor.end => Waiting do {
            stop()
            delay(3000)
            rev(30)
        }
    }
}
```

### 7.3 Reusable Flash Function

```rail
fn flash_headlight(count: Int) for loco {
    var i = 0
    while (i < count) {
        fon(0)
        delay(300)
        foff(0)
        delay(300)
        i = i + 1
    }
}

fn flash_all(count: Int) for loco {
    var i = 0
    while (i < count) {
        fon(0)
        fon(1)
        fon(2)
        delay(200)
        foff(0)
        foff(1)
        foff(2)
        delay(200)
        i = i + 1
    }
}

// Can be called from any loco context:
actor CrossingGate {
    loco 42
    state Warning {
        on sensor.active => Crossing do {
            flash_headlight(3)     // inlines with explicit addr
            flash_all(1)           // inlines with explicit addr
        }
    }
}

automation Shuttle {
    loco from throttle
    state Moving {
        on sensor.active => Waiting do {
            flash_headlight(3)     // inlines with implicit form
        }
    }
}
```

### 7.4 Multiple Locos in One Actor

```rail
actor DoubleHeader {
    loco lead = 1001
    loco trail = 1002

    state Running
    state Stopped

    state Running {
        on sensor.active => Stopped do {
            lead.stop()
            trail.stop()
        }
    }

    state Stopped {
        on sensor.inactive => Running do {
            lead.fwd(40)
            trail.fwd(40)
        }
    }
}
```

---

## 8. Comparison with Alternatives

### Option A: Explicit Parameter Threading (Rejected)

```
actor Shuttle(loco: Loco) {
    state Moving {
        on sensor.active => Waiting do {
            loco.stop()
            loco.foff(3)
        }
    }
}
```

**Rejected because**: Every nested function call would need to pass the loco explicitly. No way to establish an ambient loco context for a group of states. Cannot distinguish between loco-required and loco-optional code at the type level.

### Option B: `for loco(addr)` / `for loco(automation)` (Current — Rejected as too rigid)

```
actor Shuttle for loco(42) {
    ...
}
```

**Rejected because**: No named locos, no state-level override, no abstract parameter, no ambient context plumbing through functions. The `for` syntax is confusing (it looks like a for-loop).

### Option C: Implicit Scala-Style (Rejected)

```
actor Shuttle {
    implicit val loco: Loco = 42
    ...
}
```

**Rejected because**: Implicit resolution is too dynamic for a compile-time DSL. Rail has no runtime, so implicit-style resolution at the call site is unnecessary complexity. Scope-based context is simpler and more predictable.

### Option D: Effect System (Deferred)

```
fn flash() -> Loco ! LocoEffect {
    fwd(50)    // requires LocoEffect handler
}
```

**Deferred because**: Full effect tracking requires more type system machinery than Rail needs. The simpler `for loco` clause on functions achieves the same goal (constraining where loco commands can appear) without algebraic effects. May revisit if the language grows.

---

## 9. Migration from Current Syntax

| Current | New |
|---------|-----|
| `for loco(42)` inside actor | `loco 42` |
| `for loco(automation)` | `loco from throttle` |
| (no current equivalent) | `loco name = 42` |
| (no current equivalent) | `fn flash() for loco` |

The change is mostly syntactic. The internal representation in the compiler changes from:
- A `for_loco` field on the actor AST node
- To a general-purpose loco binding that can appear in multiple scope types

---

## 10. Implementation Plan

### Phase 1: Parser Changes
1. Add `loco` keyword (or repurpose from reserved list)
2. Add loco declaration grammar to actor, automation, state, and composite
3. Add `for loco` clause to function declarations

### Phase 2: Name Resolution
1. Add loco context stack to scope resolver
2. Wire ambient loco resolution for implicit commands
3. Wire named loco resolution for method-style commands

### Phase 3: Type Checking
1. Add `LocoBinding` type
2. Implement validation rules (context required, throttle-only, etc.)
3. Add `for loco` constraint checking at call sites

### Phase 4: Codegen
1. Implement explicit vs implicit codegen selection (context-aware)
2. Wire `SETLOCO` generation for SEQUENCE/AUTOMATION/ROUTE entry points
3. Wire `XFWD`/`XFON`/`SPEED(addr, ...)` generation for ON* handler context
4. Handle missing-explicit-form errors (e.g., `speedup()` in ON* handler)

### Phase 5: Migrate MVP
1. Update existing crossing gate example to new syntax
2. Add shuttle automation example
3. Update semantics document
4. Archive this design document as ADR

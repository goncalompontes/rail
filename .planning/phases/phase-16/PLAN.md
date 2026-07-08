# Plan: EXRAIL IR Types & Verifier

**Phase:** 16
**Created:** 2026-07-03
**Status:** confirmed
**Workflow:** standard

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | Opcode coverage | Wave 2 models ~80-85 opcodes from MVP + Subroutine + Task + Event |
| D-02 | IR structure | Wave 2: structural IR with nested IF, named entities, typed operands; Wave 3: myAutomation.h render |
| D-03 | Verifier checks | Wave 4: full semantic validation — structure, ranges, refs, PROGMEM |
| D-04 | Module location | Wave 1: `codegen/exrail/` in rail-core |
| D-05 | Lowering pass | Not covered — deferred to future phase |
| D-06 | Acceptance | All 7 criteria covered across all 5 waves |

## Execution Strategy

- Bottom-up: scaffolding → types → render → verification → tests
- Each wave produces compilable code (partial but builds)
- Wave 1 is pure structural setup, Waves 2-5 add logic

## Waves

### Wave 1: Module Scaffolding + Core Types

**Trace:** D-04 (module location), D-01 (opcode foundations)
**Files created:** `rail-core/src/codegen/mod.rs`, `rail-core/src/codegen/exrail/mod.rs`

Create the module structure and define foundational types:

1. **Create module tree:**
   - `rail-core/src/codegen/mod.rs` — declares `pub mod exrail;`
   - `rail-core/src/codegen/exrail/mod.rs` — module root, re-exports key types
   - Wire into `rail-core/src/lib.rs` — add `pub mod codegen;`

2. **Define identifier types** (newtypes for type safety):
   - `SequenceId(u32)` — identifies a named sequence/subroutine
   - `TurnoutId(u32)` — turnout number
   - `SignalId(u32)` — signal number
   - `RouteId(u32)` — route number
   - `SensorId(u32)` — sensor number
   - `LocoId(u32)` — loco address/roster slot
   - `VPin(u16)` — virtual pin (0-32767)
   - `SpeedValue(u8)` — speed step (0-127)
   - `FunctionIdx(u8)` — function number (0-28)
   - `TaskId(u8)` — task slot

3. **Define `Opcode` enum** with ~85 variants across selected categories:
   - Definitions: `Route`, `Automation`, `Sequence`, `Turnout`, `ServoTurnout`, `PinTurnout`, `Signal`, `SignalH`, `DccSignal`, `ServoSignal`, `Roster`
   - Turnout: `Throw`, `Close`, `ToggleTurnout`
   - Loco: `Fwd`, `Rev`, `Speed`, `SpeedUp`, `SlowDown`, `SpeedRel`, `Momentum`, `InvertDirection`, `EstopAll`, `Forget`, `Consist`
   - Function: `Fon`, `Foff`, `Ftoggle`, `Xfon`, `Xfoff`, `Xftoggle`, `Xfwd`, `Xrev`
   - Signal: `Red`, `Green`, `Amber`, `Drive`, `WaitWhileRed`, `Aspect`, `DccActivate`
   - Output: `Set`, `Reset`, `Blink`, `Servo`, `Neopixel`, `AnOut`, `Fade`
   - Sensor Wait: `At`, `AtGte`, `AtLt`, `After`, `AfterOverload`, `AtTimeout1`, `AtTimeout2`
   - Timing: `Delay`, `DelayMins`, `DelayMs`, `RandWait`
   - Flow: `If`, `IfNot`, `IfGte`, `IfLt`, `IfRandom`, `IfRed`, `IfAmber`, `IfGreen`, `IfClosed`, `IfThrown`, `IfLoco`, `IfStash`, `IfTimeout`, `IfReserve`, `IfAll`, `IfAny`, `Else`, `EndIf`
   - Subroutine: `Follow`, `Call`, `Return`, `RandomFollow`, `RandomCall`
   - Task: `Start`, `StartShared`, `EndTask`, `KillAll`, `Pause`, `Resume`, `AutoStart`
   - Event: `OnClose`, `OnThrow`, `OnActivate`, `OnDeactivate`, `OnChange`, `OnTime`, `OnClockTime`, `OnButton`, `OnSensor`, `OnBitmap`
   - Power: `PowerOn`, `PowerOff`, `SetPower`, `SetTrack`, `Join`, `Unjoin`
   - Other: `Pad`, `EndExrail`, `Stealth`

4. **Add `Display` impl** for `Opcode` for debugging

**Verify:** `cargo check -p rail-core` compiles with the new module. Opcode enum has all ~85 expected variants.

---

### Wave 2: Structural IR Types

**Trace:** D-01 (opcode coverage), D-02 (structural IR, named entities, typed operands)
**Files created:** `rail-core/src/codegen/exrail/ir.rs`
**Files modified:** `rail-core/src/codegen/exrail/mod.rs`

Define the structural EXRAIL IR:

1. **`ExrailProgram`** — the top-level IR container:
   ```rust
   pub struct ExrailProgram {
       pub definitions: Vec<Definition>,       // turnout, signal, route declarations
       pub sequences: Vec<Sequence>,           // named code blocks
       pub event_handlers: Vec<EventHandler>,  // event → sequence mappings
   }
   ```

2. **`Definition`** — compile-time hardware declarations:
   ```rust
   pub enum Definition {
       Turnout { id: TurnoutId, pin: VPin },
       ServoTurnout { id: TurnoutId, pin: VPin },
       PinTurnout { id: TurnoutId, pin: VPin },
       Signal { id: SignalId, kind: SignalKind, pin: VPin },
       SignalH { id: SignalId, pin: VPin },
       DccSignal { id: SignalId, address: u16, subaddr: u8 },
       ServoSignal { id: SignalId, pin: VPin },
       Route { id: RouteId, pin: VPin },
       Roster { id: LocoId, address: u16, name: Spur },
       // ... additional definition variants as needed
   }
   ```

3. **`Sequence`** — named executable block:
   ```rust
   pub struct Sequence {
       pub id: SequenceId,
       pub name: Option<Spur>,
       pub body: Vec<Inst>,
   }
   ```

4. **`EventHandler`** — event-to-sequence mapping:
   ```rust
   pub struct EventHandler {
       pub trigger: EventTrigger,
       pub handler: SequenceId,
   }

   pub enum EventTrigger {
       OnChange(VPin),
       OnButton(VPin),
       OnClose(TurnoutId),
       OnThrow(TurnoutId),
       OnActivate(VPin),
       OnDeactivate(VPin),
       OnTime { hours: u8, minutes: u8 },
       OnClockTime { minutes: u16 },
       OnSensor(SensorId),
       OnBitmap(u8),
       // ...
   }
   ```

5. **`Inst`** — typed instruction enum with block-structured IF:
   ```rust
   pub enum Inst {
       // Turnout
       Throw(TurnoutId),
       Close(TurnoutId),
       ToggleTurnout(TurnoutId),

       // Loco
       Fwd(LocoId),
       Rev(LocoId),
       Speed(LocoId, SpeedValue),
       SpeedUp(LocoId, u8),
       SlowDown(LocoId, u8),
       SpeedRel(LocoId, i8),
       Momentum(LocoId, u8),
       InvertDirection(LocoId),
       EstopAll,
       Forget(LocoId),
       Consist { lead: LocoId, trail: LocoId },

       // Function
       Fon { loco: LocoId, func: FunctionIdx },
       Foff { loco: LocoId, func: FunctionIdx },
       Ftoggle { loco: LocoId, func: FunctionIdx },

       // Signal
       Red(SignalId),
       Green(SignalId),
       Amber(SignalId),
       Drive(SignalId),
       Aspect(SignalId, u8),
       DccActivate(u16),
       WaitWhileRed(SignalId),

       // Output
       Set(VPin),
       Reset(VPin),
       Blink(VPin),
       Servo { pin: VPin, position: u8, profile: u8, duration: u16 },
       Neopixel(VPin),
       AnOut(VPin),
       Fade(VPin),

       // Sensor Wait (blocking)
       At(VPin),
       AtGte { pin: VPin, threshold: u16 },
       AtLt { pin: VPin, threshold: u16 },
       After(VPin, Option<u16>),
       AfterOverload(u8),
       AtTimeout1(VPin),
       AtTimeout2 { pin: VPin, timeout: u32 },

       // Timing
       Delay(u32),       // centiseconds
       DelayMins(u16),   // minutes
       DelayMs(u32),     // milliseconds
       RandWait(u16, u16),

       // BLOCK-STRUCTURED CONTROL FLOW (not flat labels)
       If {
           cond: IfCondition,
           then_body: Vec<Inst>,
           else_body: Vec<Inst>,
       },

       // Subroutine
       Call(SequenceId),
       Return,
       Follow(SequenceId),
       RandomFollow(Vec<SequenceId>),
       RandomCall(Vec<SequenceId>),

       // Task
       Start(SequenceId),
       StartShared(SequenceId),
       EndTask,
       KillAll,
       Pause,
       Resume,
       AutoStart(SequenceId),

       // Power
       PowerOn,
       PowerOff,
       SetPower(VPin),
       SetTrack(u8),
       Join(u8),
       Unjoin(u8),

       // Event registration (emitted in definitions context)
       // Handled via EventHandler + EventTrigger above

       // Other
       Pad,
       EndExrail,
       Stealth,
   }
   ```

6. **`IfCondition`** — typed condition for the block-structured IF:
   ```rust
   pub enum IfCondition {
       Active(VPin),             // IF(vpin)
       NotActive(VPin),          // IFNOT(vpin)
       Closed(TurnoutId),         // IFCLOSED
       Thrown(TurnoutId),        // IFTHROWN
       Red(SignalId),            // IFRED
       Green(SignalId),          // IFGREEN
       Amber(SignalId),          // IFAMBER
       Gte { pin: VPin, value: u16 },  // IFGTE
       Lt { pin: VPin, value: u16 },   // IFLT
       Random(u8),               // IFRANDOM (percent)
       Reserved(VPin),           // IFRESERVE (test-and-set)
       Loco(LocoId),             // IFLOCO
       Stashed(LocoId),          // IFSTASHED_HERE
       Timeout(u32),             // IFTIMEOUT
       All(Vec<IfCondition>),    // IF_ALL
       Any(Vec<IfCondition>),    // IF_ANY
       RouteActive(RouteId),
       RouteInactive(RouteId),
       BitmapAll(u8),
       BitmapAny(u8),
   }
   ```

7. **`SignalKind`** enum for signal type variants.

**Key structural invariants enforced by the IR:**
- IF/ELSE/ENDIF is a single `Inst::If` variant with nested `then_body` and `else_body` — invalid to have unclosed IFs
- Sequences are named entities, not raw byte offsets — impossible to have dangling FOLLOW/CALL targets
- Operands are typed newtypes (VPin, SpeedValue, etc.) — invalid values are compile errors
- Event handlers explicitly name their trigger type — invalid event/kinds are impossible

**Verify:** `cargo check -p rail-core` compiles. All constructs from the EXRAIL spec are representable.

---

### Wave 3: Render to `myAutomation.h`

**Trace:** D-02 (IR → text rendering), D-06 (deployable output)
**Files created:** `rail-core/src/codegen/exrail/render.rs`
**Files modified:** `rail-core/src/codegen/exrail/mod.rs`

Walk the structural EXRAIL IR and produce a valid `myAutomation.h` C++ header file:

1. **`ExrailProgram::render(&self) -> String`** — render entire program:
   - Opens with `#ifndef myAutomation_h` / `#define myAutomation_h` / `#include "EXRAIL2.h"`
   - Render all definitions: `TURNOUT(id, pin)`, `SIGNAL(id, kind, pin)`, `ROUTE(id, pin)`, etc.
   - Render all sequences as `SEQUENCE(id)` ... `END` blocks
   - Render all event handlers with appropriate ON* macros
   - Closes with `#endif`

2. **Sequence rendering** — `render_sequence(seq: &Sequence) -> String`:
   - Emit `SEQUENCE(id)` header
   - Walk `body: Vec<Inst>` and emit one line per instruction
   - `Inst::If { cond, then_body, else_body }` renders as:
     ```
     IF_COND(args)
       <then_body indented>
     ELSE
       <else_body indented>
     ENDIF
     ```
   - Each opcode variant emits its EXRAIL macro equivalent with typed operands rendered as values

3. **Instruction rendering** — `render_inst(inst: &Inst) -> String`:
   - `Inst::Throw(id)` → `THROW(id.0)`
   - `Inst::Speed(loco, val)` → `SPEED(loco.0, val.0)`
   - `Inst::Call(id)` → `CALL(id.0)`
   - `Inst::Follow(id)` → `FOLLOW(id.0)`
   - etc.

4. **`Display` impl for `ExrailProgram`** — delegates to `render()`

**Verify:** `cargo check -p rail-core` compiles. Hand-constructed `ExrailProgram` produces valid-looking `myAutomation.h` output.

---

### Wave 4: Verifier (`ExrailVerify`)

**Trace:** D-03 (full semantic validation), D-06-E (verifier catches errors)
**Files created:** `rail-core/src/codegen/exrail/verify.rs`
**Files modified:** `rail-core/src/codegen/exrail/mod.rs`

Implement the semantic verifier following the MIR verifier pattern:

1. **`ExrailVerify` struct** — simple state:
   ```rust
   pub struct ExrailVerify;

   impl ExrailVerify {
       pub fn verify(program: &ExrailProgram) -> Vec<VerifyError> { ... }
   }
   ```

2. **`VerifyError` enum** — typed error variants with span info:
   ```rust
   pub enum VerifyError {
       // Reference errors
       UndefinedSequence(SequenceId),
       UndefinedTurnout(TurnoutId),
       UndefinedSignal(SignalId),
       UndefinedRoute(RouteId),
       DuplicateSequence(SequenceId),
       DuplicateTurnout(TurnoutId),

       // Operand range errors
       VpinOutOfRange(VPin, u16),        // > 32767
       SpeedOutOfRange(SpeedValue),       // > 127
       FunctionOutOfRange(FunctionIdx),   // > 28

       // Structural errors
       CallStackOverflow,                 // CALL nesting > 4 levels
       ReturnWithoutCall,                 // RETURN with no matching CALL
       DeadCodeAfterReturn,               // instructions after RETURN
       EmptySequence(SequenceId),         // sequence with no body
       InconsistentIfCondition(String),   // e.g. IF_THROWN with a VPin

       // PROGMEM errors
       ProgramTooBig(usize, usize),       // (actual, max)

       // Event errors
       InvalidEventTrigger(String),
   }
   ```

3. **Verification passes** (run sequentially):
   - **Pass 1: Definition scan** — collect all defined entities (sequences, turnouts, signals, etc.) into a symbol table
   - **Pass 2: Reference validation** — walk all instructions, verify every SequenceId, TurnoutId, etc. exists in the symbol table
   - **Pass 3: Structure validation** — check body validity (no dead code after RETURN, sequences non-empty)
   - **Pass 4: Operand range validation** — check all constrained values are within spec
   - **Pass 5: CALL/RETURN analysis** — verify CALL nesting at structural level, RETURN has matching CALL, no stack overflow
   - **Pass 6: Event trigger validation** — verify event trigger types are valid

4. **Display impl** for `VerifyError` — human-readable error messages with context

**Verify:** `cargo check -p rail-core` compiles. Verifier catches intentionally-broken IR in tests.

---

### Wave 5: Tests + Clippy

**Trace:** D-06-F (tests), D-06-G (cargo test + clippy)
**Files created:** `rail-core/src/codegen/exrail/tests.rs` (or inline `#[cfg(test)]`)
**Files modified:** `rail-core/src/codegen/exrail/mod.rs`

Comprehensive test suite:

1. **IR construction tests** (unit tests for each category):
   - Build valid `ExrailProgram` instances with all opcode variants
   - Verify nested IF blocks construct correctly
   - Verify named entities resolve
   - Verify definition types

2. **Render tests:**
   - Round-trip: construct IR → render → parse/verify expected output
   - Test that `myAutomation.h` output has correct `#ifndef` guard
   - Test that all opcode variants produce expected EXRAIL macro syntax
   - Test that IF/ELSE/ENDIF renders with correct nesting
   - Test that event handlers use correct ON* macros

3. **Verifier tests:**
   - Construct IR with missing sequence → expect `UndefinedSequence` error
   - Construct IR with missing turnout → expect `UndefinedTurnout` error
   - Construct IR with dead code after RETURN → expect `DeadCodeAfterReturn` error
   - Construct IR with deep CALL nesting → expect `CallStackOverflow` error
   - Construct IR with VPIN > 32767 → expect `VpinOutOfRange` error
   - Construct IR with speed > 127 → expect `SpeedOutOfRange` error
   - Construct valid IR → expect empty error list

4. **Clippy:** `cargo clippy --all-targets -- -D warnings` passes

**Verify:** `cargo test -p rail-core` passes all tests. `cargo clippy -p rail-core -- -D warnings` clean.

---

## Wave Dependency Graph

```
Wave 1 (scaffolding) → Wave 2 (IR types) ──→ Wave 3 (render) ──→ Wave 4 (verifier) ──→ Wave 5 (tests)
```

All waves are strictly sequential (each depends on previous).

## Verification Gates

1. `cargo check -p rail-core` compiles after each wave
2. `cargo test -p rail-core` passes all tests (Wave 5)
3. `cargo clippy -p rail-core -- -D warnings` clean (Wave 5)
4. All ~85 opcodes from selected categories are represented (D-01)
5. IF/ELSE/ENDIF is block-structured in IR (D-02)
6. Named entities are used instead of raw offsets (D-02)
7. IR renders to valid `myAutomation.h` output (D-02)
8. Verifier catches structural, range, reference, and size errors (D-03)

## Constraints

- No MIR→EXRAIL lowering (deferred to future phase)
- No runtime integration (CLI, Arduino build)
- No byte encoding / PROGMEM emission (deferred to codegen phase)
- No Section, Stash, Programming Track, or Output/Display opcodes
- File structure under `codegen/exrail/`: `mod.rs`, `ir.rs`, `render.rs`, `verify.rs`

## Acceptance Checklist (from D-06)

- [ ] (A) All ~85 selected opcodes modeled as typed `Inst` variants
- [ ] (B) Block-structured control flow (IF/ELSE/ENDIF as nested structures)
- [ ] (C) Named entities (sequences, routes, signals by name/id)
- [ ] (D) IR renders to valid `myAutomation.h` output
- [ ] (E) Verifier catches: structural errors, operand range errors, reference errors, size limits
- [ ] (F) Tests covering IR construction, rendering, and verification
- [ ] (G) `cargo test` passes, `cargo clippy` clean

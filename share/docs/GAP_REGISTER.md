# Gap Register — Rail Compiler

**Last updated:** 2026-07-21
**Scope:** Post-MVP gap analysis from EXRAIL translation research

## Legend

| Priority | Meaning |
|----------|---------|
| P0 | Blocking — required for meaningful EXRAIL output |
| P1 | Important — multi-train safety, WiThrottle integration |
| P2 | Useful — state memory, enhanced condition checks |
| P3 | Nice-to-have — shorthand, cosmetics |

## ✅ Recently Closed (2026-07-21 session)

| Gap | Resolution |
|-----|-----------|
| if/else parsing | Done — `if cond { then } else { else }` compiles |
| Named field init | Done — only named init `new Type { field: val }` syntax |
| HW allocation wiring | Done — allocate pass wired, VPINs auto-populated |
| Ty::Condition | Done — `is_red()`, `is_closed()`, `is_active()` with EXRAIL lowering |
| Multi-device BindRef | Done — per-instance bind maps |
| `for_children` Block | Done — fixed cross-pool ID aliasing (specialize overflow) |
| Signal/Sensor ID semantics | Done — VPIN=ID for pin-based devices per EXRAIL spec |

## ✅ Recently Closed (2026-07-22 session)

| Gap | Resolution |
|-----|-----------|
| Loco device methods emit fabricated syntax | Fixed — `forward/reverse/function_on/function_off` now emit real explicit-cab opcodes `XFWD/XREV/XFON/XFOFF` (no shared-state side effect); `stop/set_speed` have no explicit-cab EXRAIL form at all (no XSTOP/XSPEED) and are now a compile error instead of silently racy code (COMPILER_REVIEW.md §5.1) |
| Device-typed call args never specialized | Fixed — `specialize.rs` now keys/substitutes device `BindRef` args (not just literal `Const`), so `launch`/`fork`/`send`/any proc with a device parameter resolves the caller's actual device instead of silently defaulting to id 1 (COMPILER_REVIEW.md §4.2) |
| `AT(vpin)` — blocking sensor wait | Already implemented via `sensor.wait()`; added `sensor.at()` as a same-opcode alias (both lower to `WaitCommand::At`) — `AT(vpin)` is a complete standalone statement per SPEC.md §7.5, no automatic trailing STOP |
| `AFTER(vpin, ms)` — non-blocking sensor with debounce | Done — `sensor.after(ms)` → `WaitCommand::After{vpin, debounce_ms}` |
| `launch`/`fork` → `START`/`START_SHARED` lowering | Done — no longer falls through to synchronous `CALL` |
| `send` → `SENDLOCO` lowering | Done — explicit address and device-binding forms both resolve; `START_SEND` dropped as out of scope (no distinct Rail syntax triggers it) |
| Event handlers (`on <condition> { body }`) | Done for the 6 condition-returning device methods — `on signal.is_red() { ... }`-style triggers now compile to real `ONRED`/`ONAMBER`/`ONGREEN`/`ONCLOSE`/`ONTHROW`/`ONSENSOR` handlers with a real body (COMPILER_REVIEW.md §5.10). The other 16 `EventTrigger` variants (`ONTIME`/`ONCLOCKTIME`/`ONBITMAP`/`ONBLOCKENTER`/`ONLCC`/etc.) have no Rail-level trigger syntax yet — see the new P2 entry below. |

---

## 1. EXRAIL Flow Control (P0)

All P0 items above are closed as of the 2026-07-22 session. See
`share/docs/COMPILER_REVIEW.md` for the broader compiler-review findings
(§5.1, §4.2) that motivated the Loco-opcode and specialization fixes.

---

## 2. EXRAIL Block & State Management (P1)

### P1: `loco.stop()` / `loco.set_speed()` on device-bound (explicit) locos
- **What:** Unsupported by design (compile error) — EXRAIL has no explicit-cab form for stop/speed (no `XSTOP`/`XSPEED`), and the only fallback (`SETLOCO`+bare `STOP`/`SPEED`) would corrupt the task's ambient current-loco state, unsafely under concurrency (tasks execute one opcode per `loop()` call with a full round-robin switch in between — see `share/docs/exrail/RUNTIME.md` §1.5/§6.7).
- **Rail:** `forward()`/`reverse()`/`function_on()`/`function_off()` work today via `XFWD`/`XREV`/`XFON`/`XFOFF`.
- **Real fix:** needs an ambient-loco-context language feature (ownership of "the current loco for this task" tracked per sequence/route/automation, so `SETLOCO` is only ever emitted once per task and bare `STOP`/`SPEED` become safe) — see `share/docs/LOCO_CONTEXT.md`'s draft proposal.
- **Dependencies:** LOCO_CONTEXT.md design adoption (actor/state/`loco` ambient-context syntax) — large, separate effort.
- **ETA:** N/A — blocked on language design decision

### P1: `RESERVE(block_id)` / `FREE(block_id)` — block reservation
- **What:** No mechanism to reserve virtual blocks for multi-train collision avoidance.
- **EXRAIL:** `RESERVE(my_block)` — test-and-set; `FREE(my_block)` — release
- **Rail:** Needs block type or alias-based references
- **Dependencies:** FOLLOW (loops need reservations)
- **ETA:** ~4 hours

### P1: `FOLLOW(seq_id)` — sequence looping
- **What:** No way to loop a sequence back to beginning. All procs terminate with `DONE`.
- **EXRAIL:** `FOLLOW(n)` at end of sequence → restarts sequence
- **Where:** EXRAIL IR has `ControlFlowCommand::Follow`, renderer works — never emitted
- **Dependencies:** Language construct for loops (e.g., `loop { ... }`)
- **ETA:** ~3 hours

### P1: `AUTOSTART`, `SENDLOCO` (multi-tasking startup)
- **What:** No startup sequence or multi-task launch at boot time.
- **EXRAIL:** `AUTOSTART` section, `SENDLOCO(loco, route)` for concurrent trains
- **Dependencies:** launch/fork/send lowering (P0)
- **ETA:** ~2 hours

### P1: `ROUTE(n, "name")` / `AUTOMATION(n, "name")` — WiThrottle integration
- **What:** Rail has `route` and `automation` proc kinds but they're lowered to `SEQUENCE` — no WiThrottle routing.
- **EXRAIL:** `ROUTE(1, "Main track")` appears in throttle route menus
- **Dependencies:** EXRAIL IR has `ExrailSequence::Route/Automation` variants — just need lowering to use them
- **ETA:** ~2 hours

---

## 3. EXRAIL Conditions & Timing (P2)

### P2: `IF(vpin)` / `IFNOT(vpin)` — generic VPIN condition
- **What:** Can't test arbitrary VPIN state. Only device condition methods work.
- **EXRAIL:** `IF(CHOOSE_BLK2)` — test virtual latch pin
- **Rail:** Needs raw VPIN test intrinsic
- **Dependencies:** None
- **ETA:** ~2 hours

### P2: `LATCH(vpin)` / `UNLATCH(vpin)` — virtual pin state
- **What:** No mechanism to toggle virtual pins for route alternation.
- **EXRAIL:** Alternates between station/main track via latch
- **Dependencies:** IF(vpin) (above)
- **ETA:** ~2 hours

### P2: `DELAYRANDOM(min, max)` — random delay
- **What:** Station wait times can't vary.
- **EXRAIL:** `DELAYRANDOM(10000, 15000)` — random passenger dwell
- **Dependencies:** None
- **ETA:** ~1 hour

### P2: `IFGTE(vpin, n)` / `IFLT(vpin, n)` — numeric comparison
- **What:** Can't compare analog values (e.g., `IFGTE(analog_pin, 500)`)
- **Dependencies:** None (just add Condition type variants)
- **ETA:** ~2 hours

### P2: Non-condition event handler triggers (`ONTIME`, `ONCLOCKTIME`, `ONBITMAP`, `ONBLOCKENTER`/`ONBLOCKEXIT`, `ONLCC`, etc.)
- **What:** `on <condition> { body }` (COMPILER_REVIEW.md §5.10, fixed 2026-07-22) only supports the 6 condition-returning device methods as triggers (`signal.is_red/is_green/is_amber()`, `turnout.is_closed/is_thrown()`, `sensor.is_active()`), mapping 1:1 to 6 of `codegen/ir.rs`'s 22 `EventTrigger` variants. The other 16 (time-of-day, clock-time, bitmap, block-enter/exit, LCC, rail-sync, accessory on/off, overload) have no Rail-level syntax to construct them at all — the `EventTrigger` IR shape already exists, but nothing in the parser/typechecker can produce one.
- **EXRAIL:** `ONTIME(480) { ... } DONE`, `ONBLOCKENTER(3) { ... } DONE`, etc.
- **Rail:** Needs dedicated trigger syntax/builtins per variant (e.g. a `clock_time(8, 0)` intrinsic usable as an `on` trigger) — real EXRAIL triggers are always a single fixed-identity opcode, never a compound boolean expression, so each would need its own trigger-expression form, not a generic mechanism.
- **Dependencies:** None — additive to the existing `on` grammar/lowering.
- **ETA:** ~1-2 hours per trigger family (time/clock, bitmap, block, LCC likely need separate small designs).

---

## 4. Utilities (P2-P3)

### P2: `POWERON` / `POWEROFF`
- **What:** No track power control
- **Dependencies:** None
- **ETA:** ~1 hour

### P3: `ALIAS(name, value)`
- **What:** Rail uses `let` bindings instead — aliases are a preprocessor shorthand
- **Impact:** Low — `let` achieves same result
- **ETA:** N/A (not needed)

### P3: `ROSTER(id, "name", "F0/F1/...")` — function labels
- **What:** Loco function labels (momentary/latching) not captured
- **Rail:** Loco device type exists, needs function label field
- **ETA:** ~2 hours

---

## Summary Table

| Priority | Count | Items |
|----------|-------|-------|
| P0 | 0 | closed 2026-07-22 — see above |
| P1 | 5 | loco.stop/set_speed on explicit locos, RESERVE/FREE, FOLLOW, AUTOSTART/SENDLOCO, ROUTE/AUTOMATION |
| P2 | 5 | IF(vpin)/IFNOT, LATCH/UNLATCH, DELAYRANDOM, IFGTE/IFLT, non-condition event triggers |
| P3 | 2 | ALIAS, ROSTER labels |
| **Total** | **12** | |

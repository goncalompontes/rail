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

---

## 1. EXRAIL Flow Control (P0)

### P0: `AT(vpin)` — blocking sensor wait
- **What:** No way to wait for a sensor to activate. Required for ALL automation sequences.
- **EXRAIL:** `AT(sensor_vpin) STOP` — blocks until sensor fires, then continues
- **Rail:** Needs a new intrinsic or device method, e.g. `let s = new sensor {}; at(s)`
- **Dependencies:** Sensor device type binding
- **ETA:** ~3 hours

### P0: `AFTER(vpin, ms)` — non-blocking sensor with debounce
- **What:** No way to wait for sensor activation then deactivation with timeout.
- **EXRAIL:** `AFTER(sensor_vpin, 500)` — passes sensor, release after 500ms
- **Dependencies:** AT (above)
- **ETA:** ~2 hours

### P0: `FWD/REV/STOP/SPEED` on Loco device binding
- **What:** Bare intrinsics `fwd(id)` work, but device method `loco.forward()` needs Loco type properly wired to emit correct EXRAIL.
- **EXRAIL:** `LOCO(id).FWD(speed)`, `FWD(speed)` (implicit)
- **Status:** Loco device type, methods, lowering all exist. Type checker wires through. Just needs E2E test verification with device binding.
- **Dependencies:** Test only — code exists
- **ETA:** ~1 hour

### P0: launch/fork → START/START_SHARED lowering
- **What:** `launch proc()` and `fork proc()` compile but emit synchronous `CALL` instead of concurrent `START`.
- **EXRAIL:** `launch` → `START(seq_id)`, `fork` → `START_SHARED(seq_id)` (copies loco)
- **Where:** `codegen/lower/expr.rs` lines 42-43
- **Missing:** `START_SHARED` not in EXRAIL IR yet
- **Dependencies:** None
- **ETA:** ~4 hours

### P0: send loco → SENDLOCO lowering
- **What:** `send loco proc()` compiles but emits inline execution instead of multi-tasking.
- **EXRAIL:** `send` + loco → `SENDLOCO(addr, seq_id)`, `send loco` → `START_SEND(seq_id)`
- **Where:** `codegen/lower/expr.rs` lines 44-49
- **Missing:** `SENDLOCO` and `START_SEND` not in EXRAIL IR
- **Dependencies:** None
- **ETA:** ~4 hours

---

## 2. EXRAIL Block & State Management (P1)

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
| P0 | 4 | AT, AFTER, Loco device binding, launch/fork lowering |
| P1 | 4 | RESERVE/FREE, FOLLOW, AUTOSTART/SENDLOCO, ROUTE/AUTOMATION |
| P2 | 4 | IF(vpin)/IFNOT, LATCH/UNLATCH, DELAYRANDOM, IFGTE/IFLT |
| P3 | 2 | ALIAS, ROSTER labels |
| **Total** | **14** | |

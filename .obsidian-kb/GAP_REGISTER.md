# EXRAIL Gap Register

**File:** `share/docs/GAP_REGISTER.md`

This document catalogs the tracked gaps between Rail's current EXRAIL lowering and full EXRAIL feature coverage, prioritized P0–P3.

## Priority Legend

| Priority | Meaning | Count |
|---|---|---|
| P0 | Blocking — required for meaningful EXRAIL output | 4 |
| P1 | Important — multi-train safety, WiThrottle integration | 4 |
| P2 | Useful — state memory, enhanced condition checks | 4 |
| P3 | Nice-to-have — shorthand, cosmetics | 2 |

## P0: Blocking Gaps

### AT(vpin) — Blocking Sensor Wait
**What:** No way to wait for a sensor to activate. Required for ALL automation sequences.
**EXRAIL:** `AT(sensor_vpin) STOP` — blocks until sensor fires, then continues
**Rail:** Needs a new intrinsic or device method
**Effort:** ~3 hours

### AFTER(vpin, ms) — Non-Blocking Sensor with Debounce
**EXRAIL:** `AFTER(sensor_vpin, 500)` — passes sensor, release after 500ms
**Effort:** ~2 hours

### Loco Device Binding FWD/REV/STOP/SPEED
**Issue:** Bare intrinsics work, but device method `loco.forward()` needs Loco type properly wired to emit correct EXRAIL.
**Status:** Code exists — just needs E2E test verification
**Effort:** ~1 hour

### launch/fork → START/START_SHARED Lowering
**Issue:** `launch` and `fork` emit synchronous `CALL` instead of concurrent `START`.
**EXRAIL:** `launch` → `START(seq_id)`, `fork` → `START_SHARED(seq_id)`
**Effort:** ~4 hours

### send loco → SENDLOCO Lowering
**Issue:** `send` emits inline execution instead of multi-tasking.
**EXRAIL:** `send` + loco → `SENDLOCO(addr, seq_id)`
**Effort:** ~4 hours

## P1: Important Gaps

| Gap | EXRAIL | Effort |
|---|---|---|
| `RESERVE(block_id)` / `FREE(block_id)` | Block reservation for collision avoidance | ~4h |
| `FOLLOW(seq_id)` — sequence looping | Loop sequence back to start | ~3h |
| `AUTOSTART`, `SENDLOCO` — multi-tasking startup | Concurrent train launch at boot | ~2h |
| `ROUTE(n, "name")` / `AUTOMATION(n, "name")` | WiThrottle integration | ~2h |

## P2: Useful Gaps

| Gap | EXRAIL | Effort |
|---|---|---|
| `IF(vpin)` / `IFNOT(vpin)` | Generic VPIN condition test | ~2h |
| `LATCH(vpin)` / `UNLATCH(vpin)` | Virtual latch pin alternation | ~2h |
| `DELAYRANDOM(min, max)` | Random delay for station dwell | ~1h |
| `IFGTE(vpin, n)` / `IFLT(vpin, n)` | Analog value comparison | ~2h |

## P3: Nice-to-Have

| Gap | Notes |
|---|---|
| `ALIAS(name, value)` | Already covered by `let` bindings |
| `ROSTER(id, "name", "...")` | Loco function labels |

## Recently Closed (2026-07-21 session)

| Gap | Resolution |
|---|---|
| if/else parsing | `if cond { then } else { else }` compiles |
| Named field init | `new Type { field: val }` syntax |
| HW allocation wiring | Allocate pass wired, VPINs auto-populated |
| `Ty::Condition` | `is_red()`, `is_closed()` with EXRAIL lowering |
| Multi-device BindRef | Per-instance bind maps |
| `for_children` Block | Cross-pool ID aliasing fixed |
| Signal/Sensor ID semantics | VPIN=ID per EXRAIL spec |

**Note:** This file is a summary of the canonical gap register. The authoritative version with full analysis, dependencies, and line references is at `share/docs/GAP_REGISTER.md`.

# Future Work

This document consolidates all planned, proposed, and deferred work from [[KnownIssues]], [[GAP_REGISTER]], `share/docs/LOCO_CONTEXT.md`, and the MVP deferred features list in `share/docs/RAIL_SYNTAX.md`.

## Priority Legend

| Priority | Meaning |
|---|---|
| P0 | Blocking — required for meaningful EXRAIL output |
| P1 | Important — multi-train safety, WiThrottle integration |
| P2 | Useful — state memory, enhanced condition checks |
| P3 | Nice-to-have — shorthand, cosmetics |

## EXRAIL Flow Control (P0)

Four blocking gaps prevent the compiler from producing working automation sequences:

### AT(vpin) — Blocking Sensor Wait
**EXRAIL:** `AT(sensor_vpin) STOP` — blocks until sensor fires
**Rail:** Needs a new intrinsic or device method, e.g., `let s = new sensor {}; at(s)`
**Effort:** ~3 hours

### AFTER(vpin, ms) — Non-Blocking Sensor with Debounce
**EXRAIL:** `AFTER(sensor_vpin, 500)` — passes sensor, release after 500ms
**Effort:** ~2 hours

### Loco Device Binding FWD/REV/STOP/SPEED
**Issue:** Loco commands render fabricated dot-syntax (`LOCO(id).FWD()`) that does not compile in real EXRAIL. Code exists for proper lowering but needs E2E test verification.
**Effort:** ~1 hour (testing only)

### launch/fork → START/START_SHARED Lowering
**Issue:** `launch proc()` and `fork proc()` compile but emit synchronous `CALL` instead of concurrent `START`.
**Effort:** ~4 hours

### send loco → SENDLOCO Lowering
**Issue:** `send loco proc()` emits inline execution instead of multi-tasking.
**Effort:** ~4 hours

## EXRAIL Block & State Management (P1)

### RESERVE/FREE — Block Reservation
**EXRAIL:** `RESERVE(my_block)` — test-and-set; `FREE(my_block)` — release
**Rail:** Needs block type or alias-based references
**Effort:** ~4 hours

### FOLLOW — Sequence Looping
**Issue:** All procs terminate with `DONE`. No way to loop.
**EXRAIL:** `FOLLOW(n)` at end of sequence restarts it
**Rail:** [[EXRAIL]] IR has `ControlFlowCommand::Follow` and renderer support — it is **never emitted** from the lowerer
**Effort:** ~3 hours

### ROUTE/AUTOMATION Lowering
**Issue:** Rail has `route` and `automation` proc kinds but they are lowered to `SEQUENCE` — no WiThrottle routing.
**EXRAIL:** `ROUTE(1, "Main track")` appears in throttle route menus
**Effort:** ~2 hours

## EXRAIL Conditions & Timing (P2)

### IF(vpin) / IFNOT(vpin)
**EXRAIL:** `IF(CHOOSE_BLK2)` — test virtual latch pin
**Effort:** ~2 hours

### LATCH(vpin) / UNLATCH(vpin)
**EXRAIL:** Alternates between routes via virtual pin state
**Effort:** ~2 hours

### DELAYRANDOM(min, max)
**EXRAIL:** Station wait times can vary randomly
**Effort:** ~1 hour

### IFGTE(vpin, n) / IFLT(vpin, n)
**EXRAIL:** Compare analog values
**Effort:** ~2 hours

## Utilities (P2-P3)

### POWERON / POWEROFF
Track power control. Effort: ~1 hour.

### ROSTER Function Labels
Loco function labels (momentary/latching) not captured. Effort: ~2 hours.

## Language Features (Deferred from MVP)

Listed in `share/docs/RAIL_SYNTAX.md` §12.2:

| Feature | Status | Notes |
|---|---|---|
| `for` loops | Not implemented | Keyword lexed, no parser |
| `automation` blocks | Not implemented | Keyword lexed, no parser |
| `layout { }` container | Not implemented | Keyword lexed, no parser |
| Pin declarations | Not implemented | Keyword lexed; pin allocation via `@allocated` annotation instead |
| Float literals | Not wired | `Literal::Float` declared, no lexer regex |
| String literals | Not wired | `Token::String` lexed, no parser combinator wired |
| Char literals | Not wired | `Literal::Char` declared |
| Nested composites | Not implemented | |
| Actor → EXRAIL codegen | Not implemented | Actors parse but are never type-checked, resolved, or lowered |

## Known Bugs

Bugs are tracked in [[KnownIssues]] and `share/docs/COMPILER_REVIEW.md`. This file only tracks **features and gaps**, not bugs. See [[KnownIssues]] for the current bug list.

## Infrastructure

### Dead Code Cleanup

Several components are defined but never consumed (see [[KnownIssues]] for the full list):

| Component | File | Action |
|---|---|---|
| `stdlib.rs` | `loco-core/src/stdlib.rs` | Remove or wire into pipeline |
| `#[intrinsic]` attribute | `parser/ast.rs` | Remove or wire into passes |
| `inline::apply()` | `optimizer/passes/inline.rs` | Implement or remove stub |
| `passes::mod::run_all()` | `optimizer/passes/mod.rs` | Remove dead entry point |
| `loco` binding as `Ty::Unit` | `builtins.rs` | Fix to use `Ty::Loco` |
| `CompileErrorKind::TypeMismatch` | `error.rs` | Remove or wire into type checker |
| `CompileErrorKind::BindingTypeAnnotationMismatch` | `error.rs` | Remove or wire into annotation checking |
| `DeviceKind::PinTurnout` / `DccTurnout` / etc. | `ir/ty.rs` | Wire into builtins or remove unused variants |

### Proposed Enhancements

- **LSP/IDE support** — Language server protocol integration
- **JSON diagnostics** — Machine-readable error output
- **Error codes** — E0001-style numbered errors
- **Warning infrastructure** — `#[allow(warnings)]`-style lint control
- **WebAssembly build** — Browser-based Rail playground
- **Multi-file error navigation** — Secondary location spans
- **State namespace** — Wire the aspirational third namespace into name resolution and type checking (currently doc-only; `Resolve::resolve` never visits `CompositeItem::Actor`)
- **Qualified type paths** — `other_module::SomeComposite` in type annotations currently always fails
- **Condition composition** — Allow `Condition` values to combine with `and`/`or` (currently only `Bool` can; EXRAIL supports compound conditions)
- **`for_children_mut` Block arm** — Implement the missing arm to fix the asymmetry (currently 3 of 4 callers compensate manually; `allocate.rs` does not)

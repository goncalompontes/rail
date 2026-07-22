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

## ✅ Recently Closed (2026-07-22 session, continued — panic/gap audit)

| Gap | Resolution |
|-----|-----------|
| Reachable panic: condition-method call as a block tail expression | Fixed — `infer_block`'s tail-expression branch never ran the `ConditionOutsideIf` check that `Stmt::Expr` gets, so `s.is_active()` with no trailing semicolon as a proc/startup/`on`-body's last line type-checked as `Ty::Condition` clean (the return-type check is skipped entirely when there's no annotation) and panicked later in `codegen/lower/expr.rs`'s `lower_intrinsic_call`, which explicitly asserts condition methods can't reach it outside `if`/`on`. Confirmed with a live repro before fixing. |
| DCE silently deletes every `route`/`automation` body | Fixed — `remove_dead_procs` only rooted `startup` and event handlers; `route`/`automation` procs (which have no Rail-level call syntax by design — they're WiThrottle/JMRI-invoked, not called from other Rail code) were always classified as dead code and dropped with **no error or warning at all**. Confirmed with a live repro (`route main = "..." { t.throw(); }` produced zero `SEQUENCE`/`ROUTE` output). Now `Route`/`Automation`-kind procs are always DCE roots. |
| 5 device kinds fully wired in codegen but unreachable from Rail source | Fixed — added `servo_turnout`, `dcc_turnout`, `virtual_turnout`, `dcc_signal`, `servo_signal` to `semantic/env/builtins.rs`'s `DEVICE_TYPES` table. `codegen/lower/device.rs` and `codegen/render/definitions.rs` already fully supported these `DeviceKind`s (adding a new variant without handling it there is a compile error, so nothing needed changing there) — this was purely a builtins-table gap. Verified end-to-end through `Session::compile` for each: `servo_turnout`/`servo_signal` render `SERVO_TURNOUT(id, vpin, active, inactive, profile)`/`SERVO_SIGNAL(vpin, red, amber, green)`; `dcc_turnout`/`dcc_signal` render the DCC-address `TURNOUT(id, addr, subaddr)`/`DCC_SIGNAL(id, addr, subaddr)`; `virtual_turnout` renders as `TURNOUT(id, 0, 0)` (this codebase's existing convention for a turnout with no physical output — not a distinct `VIRTUAL_TURNOUT` macro, correcting an earlier guess in this document). Reuses existing method names (`throw`/`close`/`is_closed`/`is_thrown`, `red`/`green`/`amber`/`is_red`/`is_green`/`is_amber`) so no new `DeviceMethod`/`IntrinsicCall` variants were needed. |
| Dead `loco-core/tests/e2e/` suite | Resolved — deleted, not resurrected. `compatibility.rs`/`working.rs` predated the major restructure commit, referenced deleted APIs (`semantic::session::Session`, `codegen::exrail::ir::{ExrailProgram,Inst}`), and were never wired into Cargo's test auto-discovery (no `tests/*.rs` harness file existed), so `cargo test --workspace` never ran them. `CLAUDE.md`'s Tests section updated to point at `compile.rs`'s inline tests as the equivalent full-pipeline coverage instead. |
| `delay`/`delay_mins`/`delay_random` — completely dead (empty-bodied `prelude.rail` stub, never lowered) | Fixed — new builtin free (non-device) functions, a new mechanism (`semantic/ir/free_intrinsic.rs`'s `free_intrinsics!` macro + `HirExprKind::FreeIntrinsicCall`) since these have no device receiver. Lower to real `DELAY(ms)`/`DELAYMINS(mins)`/`RANDWAIT(min_ms, max_ms)`. The vestigial `prelude.rail` stub (and the rest of `stdlib.rs`/`stdlib/*.rail` — confirmed entirely dead, never injected into compilation anywhere, a separate finding — see "Newly Found" below) had its `delay` line removed. |
| `sensor`/`signal` missing several real EXRAIL wait/pin methods | Fixed — `sensor` gained `latch()`/`unlatch()` (`LATCH`/`UNLATCH`) and `wait_gte(v)`/`wait_lt(v)`/`wait_timeout(ms)` (`ATGTE`/`ATLT`/`ATTIMEOUT`); `signal` gained a blocking `wait_red()` (`WAIT_WHILE_RED`) and per-pin `blink_red/amber/green(on_ms, off_ms)` / `fade_red/amber/green(value, ms)` (raw-VPIN `BLINK`/`FADE` on the signal's own red/amber/green pin, bypassing the `SIGNAL` macro's color semantics — signal has 3 real pins, unlike `dcc_signal`/`servo_signal`, which don't get these). |
| New generic `pin` device type | Added — `set()`/`reset()`/`blink(on_ms,off_ms)`/`fade(value,ms)`/`servo(position,profile,duration)`/`latch()`/`unlatch()`, covering all 7 `PinCommand` variants for a raw VPIN not owned by any specific device (`let gate = new pin {}; gate.latch();`). `latch`/`unlatch` are shared with `sensor` via the same `DeviceMethod` variants (`DeviceMethod::from_name` is a flat, receiver-agnostic lookup, so the same method name can't map to two different variants depending on receiver type). |

## Correction (2026-07-22, post-audit)

- **A plain, uncalled top-level `pub proc` being deleted by DCE is *not* a bug.** Earlier revisions of this document flagged it as one; that was wrong. `pub` in Rail only governs cross-module import visibility (can another module `import` and call this proc) — it does not mean "this is an EXRAIL entry point exposed externally." The only things that make a proc externally reachable in generated EXRAIL are `route`/`automation` (fixed above to always survive DCE), `startup`, and event handlers — all three are already unconditional DCE roots. An uncalled `pub proc` genuinely is dead code; DCE removing it is correct, intended behavior, not data loss.

## ⚠️ Newly Found, Not Yet Fixed (2026-07-22 panic/gap audit)

- **Turntables**: `DeviceKind`/`ExrailDefinition` and `codegen/render/definitions.rs` already model `DccTurntable`, `ExtTurntable`, and `AddTurntablePosition` (real `DCC_TURNTABLE`/`EXTT_TURNTABLE`-style macros — check `render/definitions.rs` for the exact spelling when implementing), but nothing constructs them from Rail source — no `DEVICE_TYPES` entry, and turntables need a "position" sub-concept (`AddTurntablePosition`) that doesn't map cleanly onto the existing single-`new`-expression device model. Needs its own small design pass (how does Rail declare multiple named positions on one turntable?), not just a `DEVICE_TYPES` row.
- **`loco-core/src/stdlib.rs` and `stdlib/*.rail` are entirely dead code** — `PRELUDE_SOURCE`/`TURNOUT_SOURCE`/`SENSOR_SOURCE`/`SIGNAL_SOURCE`/`LOCO_SOURCE` are `include_str!`'d real `.rail` source files with a doc comment claiming they're "injected as a virtual module... during compilation" — confirmed via grep that nothing outside `stdlib.rs` itself ever references any of these constants. The real, current device-type system (`semantic/env/builtins.rs`'s hardcoded `DEVICE_TYPES` Rust table) entirely supersedes this file-based approach; it was presumably orphaned by the same restructure that superseded the old function-call-style language (`prelude.rail`'s stubs were leftovers from that era — see the closed `delay` gap above). Needs a decision: delete `stdlib.rs`+`stdlib/*.rail` entirely (matching the `tests/e2e/` precedent above — genuinely dead, not a documentation gap), or resurrect the injection if there's a reason the file-based approach was meant to stay.
- **Deliberately deferred by user decision, not forgotten** (see change-2026-0722-012's plan): `ControlFlowCommand`'s `Return`/`Follow`/`EndTask`/`Pause`/`Resume`/`KillAll`, `TrackPowerCommand` (`POWERON`/`POWEROFF`), `BlockManagementCommand` (`RESERVE`/`FREE`/`FREEALL`), `StashCommand`, and `WaitCommand::WaitForTt` remain completely dead IR — needs careful design thought (e.g. `follow`/`return` need "current sequence" context; block/stash ids need a design decision) before adding Rail-level syntax for them.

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
| No `HAL(...)` declarations ever emitted | Fixed — `BoardType` now carries a `driver: HalDriver` (`Mcp23017`/`Pcf8574`/`Pca9685Servo`) identity; a new `codegen/lower/hal.rs` lowers each allocated board to a real `HAL(driver, firstVpin, numPins, i2cAddress)` line, verified to compile against real upstream CommandStation-EX for all three drivers (see `share/docs/COMPILE_VERIFICATION.md`). `loco-cli init` now seeds `hardware.toml` with all three board types ready to use; `loco-cli config board add` prompts for the driver. |
| No reserved VPIN/I2C range enforcement | Fixed — VPIN auto-allocation now starts at a configurable floor (`hardware.toml`'s `vpin_floor`, default 100, matching real DCC-EX's onboard-pin convention) instead of 0; the allocator now rejects the I2C-spec-reserved address blocks (0x00-0x07, 0x78-0x7F) for both explicit and auto-allocated addresses. |
| No verification that generated EXRAIL compiles for real | Closed for local dev use — `share/scripts/verify-exrail-compiles.sh` clones CommandStation-EX and runs a real PlatformIO build against generated output. Not yet wired into CI (a full AVR toolchain + firmware clone is a heavier CI cost not yet committed to). |
| No way to get generated EXRAIL into EX-Installer without manual copy-paste | Fixed — `loco-cli install` compiles the project, resolves an EX-Installer source checkout (`--ex-installer-dir` if you already have one, remembered after first use; otherwise prompts before cloning/setting one up — never silently), applies a minimal idempotent patch to it, and launches it with the generated output pre-selected via a new opt-in `--auto-config-dir` flag (added by `share/ex-installer-patch/auto-select-config.patch`, only ever passed by `loco-cli install` — the official tool is unaffected any other way it's run, and unpatched/prebuilt installs are untouched). See `share/docs/EX_INSTALLER_INTEGRATION.md`. Verified end-to-end against a real checkout (prompt-gated clone+venv+install, patch apply, idempotent re-run with no re-prompt, compile output, launch) except actual GUI rendering, which needs a real display. |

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

### ~~P1: `ROUTE(n, "name")` / `AUTOMATION(n, "name")` — WiThrottle integration~~ — stale, already done
- **Correction (2026-07-22 audit):** this entry was stale. `route`/`automation` procs *are* correctly lowered to real `ExrailSequence::Route`/`Automation` (→ `ROUTE(n, "name")`/`AUTOMATION(n, "name")`) by `codegen/lower/sequence.rs` — confirmed with a live compile. The actual bug was elsewhere: DCE (`optimizer/passes/dce.rs`) unconditionally deleted every `route`/`automation` body before it ever reached lowering, since they were never in DCE's root set — see the newly-closed DCE gap above. No remaining work here.

---

## 3. EXRAIL Conditions & Timing (P2)

### P2: `IF(vpin)` / `IFNOT(vpin)` — generic VPIN condition
- **What:** Can't test arbitrary VPIN state as an `if`/`on` condition. Only
  device condition methods work.
- **EXRAIL:** `IF(CHOOSE_BLK2)` — test virtual latch pin
- **Rail:** Needs raw VPIN test intrinsic returning `Ty::Condition` — e.g.
  `pin.is_set()`/`pin.is_reset()` on the new generic `pin` device type
  (2026-07-22: `pin` gained `set()`/`reset()`/`latch()`/`unlatch()`/etc.,
  but no condition-returning read method yet — this is the one piece of
  the raw-VPIN family still missing).
- **Dependencies:** None
- **ETA:** ~2 hours

### ~~P2: `LATCH(vpin)` / `UNLATCH(vpin)` — virtual pin state~~ — done
- **Resolution (2026-07-22):** `sensor.latch()`/`sensor.unlatch()` and the
  new generic `pin` device type's `latch()`/`unlatch()` both lower to real
  `LATCH(vpin)`/`UNLATCH(vpin)`. See the closed-gaps table above.

### ~~P2: `DELAYRANDOM(min, max)` — random delay~~ — done
- **Resolution (2026-07-22):** `delay_random(min_ms, max_ms)` lowers to
  real `RANDWAIT(min_ms, max_ms)` (that's EXRAIL's actual macro name —
  there is no `DELAYRANDOM`). See the closed-gaps table above.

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
| P1 | 4 | loco.stop/set_speed on explicit locos, RESERVE/FREE (deliberately deferred), FOLLOW (deliberately deferred), AUTOSTART/SENDLOCO |
| P2 | 3 | IF(vpin)/IFNOT (partial — `pin` type exists, no condition-returning read yet), IFGTE/IFLT, non-condition event triggers (LATCH/UNLATCH and DELAYRANDOM closed 2026-07-22 — see above) |
| P3 | 2 | ALIAS, ROSTER labels |
| **Total** | **9** | plus 4 newly-found items (turntables, dead `stdlib.rs`, deliberately-deferred command families, and this table's own count) — see "Newly Found" section above |

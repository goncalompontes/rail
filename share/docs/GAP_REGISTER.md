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
| `delay`/`delay_mins`/`delay_random` — completely dead (empty-bodied `prelude.rail` stub, never lowered) | Fixed — new builtin free (non-device) functions, a new mechanism (`semantic/ir/free_intrinsic.rs`'s `free_intrinsics!` macro + `HirExprKind::FreeIntrinsicCall`) since these have no device receiver. Lower to real `DELAY(ms)`/`DELAYMINS(mins)`/`DELAYRANDOM(min_ms, max_ms)` (this last one briefly rendered as the fabricated `RANDWAIT` — fixed, see the fuzzer-caught-bugs row below). The vestigial `prelude.rail` stub (and the rest of `stdlib.rs`/`stdlib/*.rail` — confirmed entirely dead, never injected into compilation anywhere, a separate finding — see "Newly Found" below) had its `delay` line removed. |
| `sensor`/`signal` missing several real EXRAIL wait/pin methods | Fixed — `sensor` gained `latch()`/`unlatch()` (`LATCH`/`UNLATCH`) and `wait_gte(v)`/`wait_lt(v)`/`wait_timeout(ms)` (`ATGTE`/`ATLT`/`ATTIMEOUT`); `signal` gained a blocking `wait_red()` (`WAIT_WHILE_RED`) and per-pin `blink_red/amber/green(on_ms, off_ms)` / `fade_red/amber/green(value, ms)` (raw-VPIN `BLINK`/`FADE` on the signal's own red/amber/green pin, bypassing the `SIGNAL` macro's color semantics — signal has 3 real pins, unlike `dcc_signal`/`servo_signal`, which don't get these). |
| New generic `pin` device type | Added — `set()`/`reset()`/`blink(on_ms,off_ms)`/`fade(value,ms)`/`servo(position,profile,duration)`/`latch()`/`unlatch()`, covering all 7 `PinCommand` variants for a raw VPIN not owned by any specific device (`let gate = new pin {}; gate.latch();`). `latch`/`unlatch` are shared with `sensor` via the same `DeviceMethod` variants (`DeviceMethod::from_name` is a flat, receiver-agnostic lookup, so the same method name can't map to two different variants depending on receiver type). |
| 5 real bugs found by `examples/fuzz_exrail_ir.rs` (new IR-level fuzzer, real-firmware compile) — all had passed every existing unit test | Fixed — (1) the renderer unconditionally wrapped output in an `#ifndef myAutomation_h`/`#define`/`#endif` include guard; real CommandStation-EX deliberately `#include`s `myAutomation.h` multiple times with different macro definitions per pass (duplicate-sequence check, real code generation) — the guard made later passes see an empty file, which broke the build outright the moment a sequence used a macro not given a harmless definition in that pass (real DCC-EX example files have no guard either). (2) `ExrailDefinition::Sensor` rendered a fabricated `SENSOR(id, vpin)` macro — real EXRAIL has **no** sensor declaration macro at all (sensors are referenced directly by VPIN in `AT`/`AFTER`/`IF`); now renders the closest real equivalent, `JMRI_SENSOR(vpin)`. (3) `servo_profile_str` rendered uppercase profile names (`MEDIUM`) but `PCA9685::ProfileType`'s real enum is PascalCase (`Medium`) — every `servo_turnout`/`servo_signal`/`pin.servo()` compile with a non-Instant profile was silently broken. (4) `HalDriver::Pca9685Servo::macro_name()` returned the fabricated `Servo_PCA9685` — the real class is `PCA9685` — correcting a false verification claim in `share/docs/COMPILE_VERIFICATION.md` from earlier this session. (5) `TimingCommand::RandWait` (`delay_random`) rendered `RANDWAIT(min_ms, max_ms)` — `RANDWAIT` is only the internal opcode name (`OPCODE_RANDWAIT`) the real `DELAYRANDOM` macro's own expansion uses, never a user-facing macro; fixed to render `DELAYRANDOM`. |
| `latch()`/`unlatch()` could silently produce a real-firmware-rejected VPIN | Fixed — but the root-cause model in an earlier revision of this entry was **wrong** and worth recording: `LATCH(id)`/`UNLATCH(id)` were assumed to address a separate "flag id" namespace distinct from VPIN space. Verified directly against `CommandStation-EX`'s own source (`EXRAIL2.h`/`EXRAIL2.cpp`) instead of assuming: `RMFT2::setFlag(VPIN id, ...)`/`getFlag(VPIN id, ...)` take a real `VPIN`, indexing one small shared `flags[256]` array (different *bits* of the same byte cover `LATCH`, `RESERVE`/`FREE`, and — via a separate compiler-assigned "sigslot" translation, not the raw id — signal state). So `LATCH`/`UNLATCH` were already doing the conceptually right thing (passing the receiver's real VPIN straight through) — the actual bug was narrower: nothing checked that VPIN was `<256` (this compiler's own `vpin_floor` + ordinary allocation growth routinely produces vpins in the hundreds once several boards/devices are declared) before emitting it. Fixed with a bounds check in `codegen/lower/expr.rs` (`check_flag_vpin`) that pushes a `LowerErrorKind::FieldError` instead of silently emitting a `LATCH`/`UNLATCH` line real firmware's own `static_assert(id>=0 && id<MAX_FLAGS)` rejects — no new type, no signature change. `examples/fuzz_exrail_ir.rs` went from 4/10 to 10/10 real-firmware compiles passing on its default seed once this and the fuzzer's own `LATCH` generation (now correctly bounded to `<256`, `random_flag_vpin`) were both fixed. Also fixed while investigating: `codegen/types.rs`'s `BlockId` doc comment claimed the same wrong "separate namespace" model for the (still-deferred) `RESERVE`/`FREE` — corrected to note it's the identical VPIN-indexed `flags[]` mechanism, not an independent id kind, so a future implementer doesn't inherit the same wrong assumption. |

## Correction (2026-07-22, post-audit)

- **A plain, uncalled top-level `pub proc` being deleted by DCE is *not* a bug.** Earlier revisions of this document flagged it as one; that was wrong. `pub` in Rail only governs cross-module import visibility (can another module `import` and call this proc) — it does not mean "this is an EXRAIL entry point exposed externally." The only things that make a proc externally reachable in generated EXRAIL are `route`/`automation` (fixed above to always survive DCE), `startup`, and event handlers — all three are already unconditional DCE roots. An uncalled `pub proc` genuinely is dead code; DCE removing it is correct, intended behavior, not data loss.

## ⚠️ Newly Found, Not Yet Fixed (2026-07-22 panic/gap audit)

- **Turntables**: `DeviceKind`/`ExrailDefinition` and `codegen/render/definitions.rs` already model `DccTurntable`, `ExtTurntable`, and `AddTurntablePosition` (real `DCC_TURNTABLE`/`EXTT_TURNTABLE`-style macros — check `render/definitions.rs` for the exact spelling when implementing), but nothing constructs them from Rail source — no `DEVICE_TYPES` entry, and turntables need a "position" sub-concept (`AddTurntablePosition`) that doesn't map cleanly onto the existing single-`new`-expression device model. Needs its own small design pass (how does Rail declare multiple named positions on one turntable?), not just a `DEVICE_TYPES` row.
- **`loco-core/src/stdlib.rs` and `stdlib/*.rail` are entirely dead code** — `PRELUDE_SOURCE`/`TURNOUT_SOURCE`/`SENSOR_SOURCE`/`SIGNAL_SOURCE`/`LOCO_SOURCE` are `include_str!`'d real `.rail` source files with a doc comment claiming they're "injected as a virtual module... during compilation" — confirmed via grep that nothing outside `stdlib.rs` itself ever references any of these constants. The real, current device-type system (`semantic/env/builtins.rs`'s hardcoded `DEVICE_TYPES` Rust table) entirely supersedes this file-based approach; it was presumably orphaned by the same restructure that superseded the old function-call-style language (`prelude.rail`'s stubs were leftovers from that era — see the closed `delay` gap above). Needs a decision: delete `stdlib.rs`+`stdlib/*.rail` entirely (matching the `tests/e2e/` precedent above — genuinely dead, not a documentation gap), or resurrect the injection if there's a reason the file-based approach was meant to stay.
- **Deliberately deferred by user decision, not forgotten** (see change-2026-0722-012's plan): `ControlFlowCommand`'s `Return`/`Follow`/`EndTask`/`Pause`/`Resume`/`KillAll`, `TrackPowerCommand` (`POWERON`/`POWEROFF`), `BlockManagementCommand` (`RESERVE`/`FREE`/`FREEALL`), `StashCommand`, and `WaitCommand::WaitForTt` remain completely dead IR — needs careful design thought (e.g. `follow`/`return` need "current sequence" context; block/stash ids need a design decision) before adding Rail-level syntax for them.

### Findings from the real-world EXRAIL corpus pass (2026-07-22)

`loco-core/tests/fixtures/real_exrail/*.h` (18 real files: DCC-EX's own
example header and 18 documented snippets, plus 10 real user layouts
fetched from public GitHub repos) surfaced gaps beyond what static analysis
alone had found. 9 representative examples were hand-converted to the
expressible subset of Rail and compile successfully
(`loco-core/tests/fixtures/converted/*.rail`, verified by
`loco-core/tests/exrail_examples.rs`); the rest of each real file's content
is genuinely not yet expressible:

- ~~**Ambient/implicit loco control**~~ — **fixed (2026-07-22).** Confirmed
  it's used pervasively in real EXRAIL (`FWD`/`REV`/`STOP`/`FON`/`FOFF` with
  no explicit loco binding — DCC-EX's own shuttle/station examples,
  `petegsx_esp32_dev.h`'s `AUTOMATION(100, "Throttle Handoff")`), but the
  "completely unreachable, `implicit_id` never bound to any name" claim
  made here was **wrong** — rechecked while planning the fix and found
  `semantic/check/resolve.rs` already had a fully-wired `inject_loco`
  mechanism giving every proc/route/automation/startup/event-handler body
  a synthetic `loco` binding, correctly lexically scoped (shadowable by a
  user's own `let loco = ...`) — just typed `Ty::Unit` instead of
  `Ty::Device(implicit_id)`, so it type-checked to nothing usable. Fixed:
  `Env` now threads `implicit_loco` through to `inject_loco`; lowering
  (`codegen/lower/expr.rs`) now checks `DeviceKind::ImplicitLoco` via a new
  `is_ambient_loco` helper and branches `LocoForward`/`LocoReverse`/
  `LocoFunctionOn`/`LocoFunctionOff`/`LocoStop`/`LocoSetSpeed` to the real
  ambient commands (`LocoCommand`/`FunctionCommand` → bare `FWD`/`REV`/
  `STOP`/`SPEED`/`FON`/`FOFF`) instead of always treating the receiver as
  an explicit-cab device. `loco.stop()`/`loco.set_speed()` are now allowed
  (and safe) specifically for the ambient binding — the explicit-cab
  concurrency concern below only applies to a real declared device. Also
  added `set_loco(addr)` → `SETLOCO(addr)` (`ExplicitLocoCommand::SetLoco`,
  already modeled/rendered correctly, just never constructed).
- ~~**`PRINT`/`SERIAL`/`JOIN`/`UNJOIN`/`READ_LOCO`**~~ — **fixed
  (2026-07-22)**, added as new free functions (`print`/`serial`/`join`/
  `unjoin`/`read_loco`) alongside `poweron()`/`poweroff()`
  (`TrackPowerCommand`, also previously unreachable). `ROUTE_CAPTION`/
  `ROUTE_ACTIVE`/`ROUTE_INACTIVE`/`ROUTE_HIDDEN` remain open — they need a
  way to reference a declared `route`/`automation`'s auto-assigned
  `SequenceId` from elsewhere, closer to `launch`/`fork`/`send`'s existing
  proc-to-sequence resolution than a plain free-function `Int` arg, so
  left out of this simple-direct-translation round. All of these were
  already modeled in the IR and renderer (`OutputCommand`, `RouteCommand`,
  `DccCommand::{Join,Unjoin,ReadLoco}`, `TrackPowerCommand` in
  `codegen/ir.rs`, real render arms in `codegen/render/mod.rs`/
  `statements.rs`) — same pattern as `TimingCommand`/`PinCommand`/etc.
  found earlier this session: fully wired IR/codegen, zero Rail-level
  syntax to reach any of it. Seen throughout the real-world corpus:
  `ROUTE_CAPTION`/`ROUTE_ACTIVE`/`ROUTE_INACTIVE` in `drakenya_csb1.h`,
  `JOIN`/`UNJOIN`/`READ_LOCO` in DCC-EX's own "Drive-Away Launch" example.
  Still open, and still needing the same `check_flag_vpin`-style bounds
  check reused, not just a lowering arm: `reserve(block_id)`/
  `free_block(block_id)`/`free_all()` (`BlockManagementCommand`).
- **`SET_TRACK(track, mode)`** (per-track DC/DCC mode, e.g.
  `drakenya_csb1.h`'s DC/DCC output switching) — genuinely **not modeled
  anywhere**, unlike the above (confirmed by grep: zero matches for
  `SET_TRACK`/`SetTrack`/`TrackMode` in `codegen/ir.rs` or
  `codegen/render/`).
- **`STEALTH(...)`/`STEALTH_GLOBAL(...)`** (raw embedded C++ escape
  hatches — `bmrg_holgat_main.h` uses this extensively for a custom
  analog-signal-driving callback) — likely **out of scope by design**
  rather than a gap to close: Rail is a real DSL with its own type system,
  not a C++ templating layer, so an escape hatch to arbitrary C++ would
  undermine the whole point of compiling to EXRAIL safely. Worth an
  explicit design decision either way, not a silent non-goal.
- **HAL device types beyond the 3 already supported** (`MCP23017`,
  `PCF8574`, `PCA9685`) — real layouts use `EXIOExpander`,
  `EXTurntable`, `EXSensorCAM`, and `HALDisplay<OLED>`
  (`petegsx_study_shelf.h` uses 4 of these in one file). `HalDriver`
  (`codegen/hw/config.rs`) would need new variants per driver, each with
  its own construction/config shape.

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

### ~~P1: `loco.stop()` / `loco.set_speed()` on device-bound (explicit) locos~~ — narrowed and partly closed (2026-07-22)
- **What (still true, for a real declared device only):** `let l = new loco {addr}; l.stop();` remains unsupported by design (compile error) — EXRAIL has no explicit-cab form for stop/speed (no `XSTOP`/`XSPEED`), and the only fallback (`SETLOCO`+bare `STOP`/`SPEED`) would corrupt the task's ambient current-loco state, unsafely under concurrency (tasks execute one opcode per `loop()` call with a full round-robin switch in between — see `share/docs/exrail/RUNTIME.md` §1.5/§6.7). `forward()`/`reverse()`/`function_on()`/`function_off()` on a declared device still work via `XFWD`/`XREV`/`XFON`/`XFOFF`, unchanged.
- **Closed for the ambient case:** an "ambient-loco-context" mechanism didn't need to be newly designed — `semantic/check/resolve.rs` already had a partially-built one (`inject_loco`, giving every proc/route/automation/startup/event-handler body an implicit `loco` binding, correctly lexically scoped/shadowable — just typed `Ty::Unit`, so unusable). Fixed by typing it to the real `ImplicitLoco` device and branching lowering on that device kind — see the closed-gaps table above. `loco.stop()`/`loco.set_speed()` are now real and safe specifically on this ambient binding (the concurrency concern above doesn't apply — it's the task acting on its own current loco), plus a new `set_loco(addr)` free function for `SETLOCO`.
- **Note:** `share/docs/LOCO_CONTEXT.md`'s much more elaborate draft proposal (scoped `loco <addr>` declarations, named locos, `for loco` function requirements, actor/state integration) remains an alternate, unadopted design — what shipped is the simpler mechanism the codebase already had scaffolding for (one implicit `loco` name, always in scope, referring to whatever loco the task is currently running as), not that proposal. Worth reconciling the two documents if `LOCO_CONTEXT.md`'s richer scoping is still wanted later.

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
  real `DELAYRANDOM(min_ms, max_ms)`. (This entry briefly, incorrectly,
  said the renderer emits `RANDWAIT` instead and that `DELAYRANDOM` wasn't
  real — backwards: `RANDWAIT` is only the internal opcode name
  `DELAYRANDOM`'s own macro expansion uses, never a user-facing macro. The
  renderer really did emit `RANDWAIT` at the time that was written — a
  real bug, caught and fixed via `examples/fuzz_exrail_ir.rs` against real
  firmware, see the closed-gaps table above.)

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
| P1 | 3 | RESERVE/FREE (deliberately deferred), FOLLOW (deliberately deferred), AUTOSTART/SENDLOCO (loco.stop/set_speed on explicit locos closed for the ambient case 2026-07-22 — see above; remains intentional, by-design behavior for explicit devices, not an open gap) |
| P2 | 3 | IF(vpin)/IFNOT (partial — `pin` type exists, no condition-returning read yet), IFGTE/IFLT, non-condition event triggers (LATCH/UNLATCH and DELAYRANDOM closed 2026-07-22 — see above) |
| P3 | 2 | ALIAS, ROSTER labels |
| **Total** | **9** | plus 4 newly-found items (turntables, dead `stdlib.rs`, deliberately-deferred command families, and this table's own count) — see "Newly Found" section above |

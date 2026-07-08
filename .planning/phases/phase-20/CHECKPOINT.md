# Checkpoint

**Saved:** 2026-07-07
**Phase:** 20
**Status:** verified
**Plan confirmed:** yes

## What was done

Phase 20 implemented the full loco and call semantics in the parser and recode pipeline:

- **Route/automation syntax**: `route name = "desc" { }` / `automation name = "desc" { }` with identifier names for cross-referencing
- **`fork` statement**: async call sharing current loco (`START_SHARED`)
- **`send` statement**: async call with explicit/transferred loco (`SENDLOCO`/`START_SEND`)
- **`ProcKind`**: added `ProcKind { Proc, Route, Automation }` tag on `ProcDef`
- **Loco binding**: implicit `loco` injected into rib stack for all sequence types
- **Recode pipeline**: full declare/define/resolve wiring for all new constructs
- **MIR lowering**: `Op::Fork`, `Op::Send`, `Op::Launch` all distinguished

### Findings at end of session

Designed the DeviceDef architecture — a `Ty::Device(Id<DeviceDef>)` type for EXRAIL hardware devices (Turnout, Signal, Sensor, Loco, etc.) that replaces the stdlib `.rail` file approach. Device methods are plain `ProcDef` entries with `intrinsic: Option<ExrailIntrinsic>` set, so the type checker handles them identically to user-defined methods. Registration happens via `register_builtins()` in `Env`, injecting type names, constructor procs, and method defs into every module's namespace before `declare()`.

## What's next

Start Phase 21 — implement the DeviceDef builtin system:
1. Add `DeviceKind`, `DeviceDef`, `Ty::Device` to `recode/ty.rs`
2. Add `devices: IdVec<DeviceDef>` to `recode/store.rs`
3. Add `register_builtins()` to `recode/env.rs`
4. Update type checker to handle device method resolution
5. Wire codegen to emit `ExrailIntrinsic` from `ProcDef.intrinsic`

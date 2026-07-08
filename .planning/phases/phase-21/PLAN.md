# Plan: DeviceDef Builtin System

**Phase:** 21
**Date:** 2026-07-08
**Status:** confirmed
**Workflow:** standard (plan → execute → verify)

## Decision Trace

| Decision | Topic | Value |
|----------|-------|-------|
| D-01 | Target pipeline | Recode pipeline |
| D-02 | Device type set | Turnout, Signal, Sensor, Loco, Roster (5 types) |
| D-03 | Implementation scope | Level C — Tasks 1-4 only (types, DefStore, register_builtins, verify) |
| D-04 | Acceptance criteria | Unit tests + compilation check |
| D-05 | Workflow class | Standard |

## Deferred to Phase 22

- Type checker integration (Task 5)
- Codegen integration — Fon/Foff, ExrailDefinition expansion (Task 6)
- 10 EXRAIL device sub-variants

## Wave Structure

```
Wave 1 (Task 1 — types)
  │
  ▼
Wave 2 (Task 2 — register_builtins)
  │
  ▼
Wave 3 (Tasks 3-4 verify + unit tests + compilation check)
```

---

## Wave 1: DeviceDef Types

**Files:** `recode/ty.rs`, `recode/store.rs`
**D-XX trace:** D-01, D-02, D-03
**Estimated effort:** ~80 lines new code

### Step 1.1 — DeviceKind enum (ty.rs)

Add `DeviceKind` enum with these variants (per D-02):
- `Turnout`, `Signal`, `Sensor`, `Loco`, `Roster`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Turnout,
    Signal,
    Sensor,
    Loco,
    Roster,
}
```

Sub-variants (TurnoutLinear, PinTurnout, ServoTurnout, VirtualTurnout, SignalH, VirtualSignal, DccSignal, DccXSignal, ServoSignal, NeopixelSensor) are deferred.

### Step 1.2 — DeviceDef struct (ty.rs)

```rust
#[derive(Debug)]
pub struct DeviceDef {
    pub kind: DeviceKind,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
}
```

### Step 1.3 — Ty::Device variant (ty.rs)

Add `Device(Id<DeviceDef>)` to the `Ty` enum:
```rust
pub enum Ty {
    // ... existing variants ...
    Device(Id<DeviceDef>),
}
```

### Step 1.4 — DefStore devices field (store.rs)

Add `devices: IdVec<DeviceDef>` to `DefStore`:
```rust
pub struct DefStore {
    comps: IdVec<CompDef>,
    procs: IdVec<ProcDef>,
    binds: IdVec<BindDef>,
    devices: IdVec<DeviceDef>,  // NEW
}
```

### Step 1.5 — DefStore accessors (store.rs)

Following the existing allocate/define/insert/get pattern:

```rust
pub fn allocate_device(&mut self) -> Id<DeviceDef> { self.devices.allocate() }
pub fn define_device(&mut self, id: &Id<DeviceDef>, def: DeviceDef) { self.devices.assign(id, def); }
pub fn insert_device(&mut self, def: DeviceDef) -> Id<DeviceDef> { self.devices.insert(def) }
pub fn device(&self, id: Id<DeviceDef>) -> &DeviceDef { self.devices.get(&id) }
```

### Verification

- `cargo build -p rail-core` passes
- No new clippy warnings

---

## Wave 2: register_builtins() in Env

**File:** `recode/env.rs`
**Depends on:** Wave 1 (Ty::Device, DeviceDef, DefStore must exist)
**D-XX trace:** D-01, D-02, D-03
**Estimated effort:** ~100 lines new code

### Step 2.1 — Add register_builtins() method to Env

```rust
impl<'prog> Env<'prog> {
    pub fn register_builtins(&mut self) {
        for (_, module) in self.modules.iter_mut() {
            let ModuleKind::File(module) = module else { continue; };

            // Register device types
            for (type_name, kind, _methods) in Self::DEVICE_TYPES {
                let id = self.store.allocate_device();
                let methods = _methods.iter().map(|(name, _)| {
                    let proc_def = ProcDef {
                        kind: ProcKind::Proc,
                        params: SmolVec::new(),  // param details deferred
                        ret: Some(Ty::Unit),
                    };
                    (*name, self.store.insert_proc(proc_def))
                }).collect();
                let def = DeviceDef { kind, methods };
                self.store.define_device(&id, def);
                module.namespace.insert_type(type_name, Ty::Device(id));
            }
        }
    }
}
```

### Step 2.2 — Wire into Env::build()

Insert call between Env construction and `declare()`:

```rust
let mut env = Env { modules, root_id, store, arena };
env.register_builtins();     // ← NEW
env.declare(&mut diags);
```

### Step 2.3 — Device type table

Define a static table of the 5 device types:

| Type name | DeviceKind | Methods |
|-----------|-----------|---------|
| `"turnout"` | `Turnout` | `throw`, `close` |
| `"signal"` | `Signal` | `red`, `green`, `amber` |
| `"sensor"` | `Sensor` | `wait` |
| `"loco"` | `Loco` | `forward`, `reverse`, `stop`, `set_speed`, `function_on`, `function_off` |
| `"roster"` | `Roster` | *(none)* |

**Key design rules from discussion:**
- ❌ No PascalCase constructor procs — use `new <type> { ... }` syntax instead
- ❌ No flat method procs in namespace — methods are only accessible as `obj.method()` via `DeviceDef.methods` lookup
- Device methods are stored as `ProcDef` entries in `DefStore.procs` and wired into `DeviceDef.methods`
- Only type names (`turnout`, `signal`, etc.) are registered in namespace `types`

### Verification

- `cargo build -p rail-core` passes
- No new clippy warnings

---

## Wave 3: Verification + Tests

**Files:** `recode/namespace.rs`, `recode/resolve.rs`, `recode/ty.rs`, `recode/store.rs`, `recode/env.rs`
**Depends on:** Wave 2
**D-XX trace:** D-03 (verify), D-04 (tests)
**Estimated effort:** ~60 lines new code

### Step 3.1 — Verify namespace integration (Task 3)

Confirm `Namespace::types: HashMap<Spur, Ty>` already accepts `Ty::Device(Id<DeviceDef>)` — no code changes expected. The HashMap value type is `Ty` and the new variant is `Ty::Device(...)`.

### Step 3.2 — Verify resolver integration (Task 4)

Confirm `walk_route_or_auto` in `resolve.rs` line 83 currently injects `loco` as `Ty::Unit`. This placeholder stays for Phase 21 (will become `Ty::Device` in Phase 22 when type checker is implemented).

### Step 3.3 — Unit tests in ty.rs (D-04)

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_kind_variants() {
        assert!(matches!(DeviceKind::Turnout, DeviceKind::Turnout));
        assert!(matches!(DeviceKind::Signal, DeviceKind::Signal));
        assert!(matches!(DeviceKind::Sensor, DeviceKind::Sensor));
        assert!(matches!(DeviceKind::Loco, DeviceKind::Loco));
        assert!(matches!(DeviceKind::Roster, DeviceKind::Roster));
    }

    #[test]
    fn device_def_round_trip() {
        let mut store = DefStore::new();
        let id = store.allocate_device();
        let def = DeviceDef {
            kind: DeviceKind::Turnout,
            methods: SmolVec::new(),
        };
        store.define_device(&id, def);
        let retrieved = store.device(id);
        assert_eq!(retrieved.kind, DeviceKind::Turnout);
    }
}
```

### Step 3.4 — Unit tests in store.rs (D-04)

Test allocate/define/retrieve DeviceDef round-trip through DefStore.

### Step 3.5 — Unit tests in env.rs (D-04)

Test register_builtins() after Env build:
- Verify type name registration: `lookup_type("turnout")` returns `Some(Ty::Device(_))`
- Verify methods do NOT appear as procs in namespace (no `throw`, `close`, etc. in `procs`)
- Verify all 5 type names exist

### Step 3.6 — Compilation check

```
cargo build -p rail-core
```
- Zero errors
- Zero new warnings
- No new clippy violations (run `cargo clippy -p rail-core` to confirm)

### Acceptance Criteria (D-04)

- [ ] `cargo build -p rail-core` passes with zero errors
- [ ] No new clippy warnings
- [ ] Unit tests in ty.rs: DeviceKind variant matching
- [ ] Unit tests in store.rs: DeviceDef allocate/define/retrieve round-trip
- [ ] Unit tests in env.rs: register_builtins() verification (type names present, method names absent from namespaces)
- [ ] All 5 device types registered (Turnout, Signal, Sensor, Loco, Roster)
- [ ] No PascalCase constructors in namespace
- [ ] No method procs in namespace (only in DeviceDef.methods)

## File Summary

| File | Change | Est. Lines |
|------|--------|-----------|
| `recode/ty.rs` | Add DeviceKind, DeviceDef, Ty::Device | +40 |
| `recode/store.rs` | Add devices IdVec + accessors | +15 |
| `recode/env.rs` | Add register_builtins() + wire into build() | +100 |
| `recode/namespace.rs` | Verify only — no changes expected | — |
| `recode/resolve.rs` | Verify only — no changes expected | — |
| **Total** | | **~155 lines** |

## Out of Scope (Phase 22+)

- Type checker support for Ty::Device (expression inference, constructor validation, method dispatch)
- Codegen: Fon/Foff in ExrailIntrinsic
- Codegen: ExrailDefinition expansion for all device variants
- 10 EXRAIL device sub-variants (TurnoutLinear, PinTurnout, etc.)
- Recode pipeline integration into Session::compile()
- Changes to production pipeline (semantic/, optimizer/, codegen/)

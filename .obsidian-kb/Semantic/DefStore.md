# DefStore

**File:** `loco-core/src/semantic/check/store.rs`

The `DefStore` is the central registry for all typed definitions after [[Semantic/NameResolution]].

```mermaid
flowchart LR
    subgraph pools["DefStore Pools"]
        direction TB
        comps["IdVec~CompDef~<br/>composite types"]
        procs["IdVec~ProcDef~<br/>procedures, routes, methods"]
        binds["IdVec~BindDef~<br/>variable bindings (Ty wrapper)"]
        devices["IdVec~DeviceDef~<br/>device definitions"]
    end

    subgraph construction["Two-Phase Construction"]
        allocate["allocate_*(id) → reserve slot"]
        define["define_*(id, data) → fill slot"]
    end

    pools --> construction

    subgraph users["Consumers"]
        nres["Name Resolution<br/>(Env::build Pass 5)"]
        tcheck["Type Checker<br/>(lookup by Id)"]
        hbuild["HirBuilder<br/>(BindId references)"]
    end

    nres --> pools
    tcheck --> pools
    hbuild --> pools
```

```rust
pub struct DefStore<'prog> {
    pub comps: IdVec<CompDef<'prog>>,
    pub procs: IdVec<ProcDef<'prog>>,
    pub binds: IdVec<BindDef>,
    pub devices: IdVec<DeviceDef<'prog>>,
}
```

| Pool | Contents |
|---|---|
| `comps` | User-defined composite types (`CompDef`) |
| `procs` | All procedures including built-in device methods (`ProcDef`) |
| `binds` | Module-level and local variable bindings (`BindDef` wrapping `Ty`) |
| `devices` | Built-in device type definitions (`DeviceDef`) |

## Allocation Pattern

```rust
let proc_id = store.procs.allocate();
store.procs.assign(proc_id, ProcDef { ... });
```

All pools are [[Core/IdSystem#IdVec|IdVec<T>]], enabling two-phase construction (forward references during name resolution).

## Key Operations

```rust
fn allocate_comp(&mut self) -> Id<CompDef>
fn define_comp(&mut self, id: &Id<CompDef>, def: CompDef)
fn comp(&self, id: Id<CompDef>) -> &CompDef

fn allocate_proc(&mut self) -> Id<ProcDef>
fn define_proc(&mut self, id: &Id<ProcDef>, def: ProcDef)
fn insert_proc(&mut self, def: ProcDef) -> Id<ProcDef>  // allocate + define
fn proc(&self, id: Id<ProcDef>) -> &ProcDef
fn proc_mut(&mut self, id: Id<ProcDef>) -> &mut ProcDef

fn allocate_bind(&mut self) -> Id<BindDef>
fn define_bind(&mut self, id: &Id<BindDef>, def: BindDef)

fn allocate_device(&mut self) -> Id<DeviceDef>
fn define_device(&mut self, id: &Id<DeviceDef>, def: DeviceDef)
fn device(&self, id: Id<DeviceDef>) -> &DeviceDef
```

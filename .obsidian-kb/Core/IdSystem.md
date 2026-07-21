# ID System

**File:** `loco-core/src/core/id.rs`, `id_vec.rs`, `id_map.rs`

The ID system provides type-safe handles backed by numeric indices. Different ID kinds are distinct Rust types, making cross-kind mixups a compile-time error.

## Id\<T\>

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id<T>(NonZeroUsize, PhantomData<fn() -> T>);
```

The `PhantomData<fn() -> T>` ensures `Id<T>` is invariant in `T` (no `Id<Turnout>` → `Id<DeviceDef>` coercion). `NonZeroUsize` enables `Option<Id<T>>` size optimization (same size as `usize`).

**ID kinds used throughout:**
- `Id<ModuleKind>` — module handle
- `Id<ProcDef>` — procedure definition handle
- `Id<CompDef>` — composite definition handle
- `Id<DeviceDef>` — device definition handle
- `Id<BindDef>` — binding definition handle
- `Id<HirExpr>` — HIR expression handle (per-block pool)

## IdVec\<T\>

```rust
pub struct IdVec<T>(Vec<Slot<T>>);
```

Two-phase construction:

```rust
let id = vec.allocate();    // Reserves slot, returns Id<T>
vec.assign(id, value);      // Fills slot (double-assign guarded in debug)
let val = &vec[id];         // Indexing by Id<T>
```

| Operation | Behavior |
|---|---|
| `allocate()` | Returns `Id<T>`, reserves slot |
| `assign(id, value)` | Fills slot (debug: panics on double assign) |
| `vec[id]` | Panics if slot not yet assigned |
| `iter()` | Skips unassigned slots |

## IdMap\<K, V\>

```rust
pub struct IdMap<K, V>(Vec<Option<V>>, PhantomData<K>);
```

Simpler than IdVec: `Vec<Option<V>>` indexed by `Id<K>`.

| Operation | Behavior |
|---|---|
| `insert(id, value)` | Sets slot (no double-insert guard) |
| `get(id)` | Returns `Option<&V>` |
| `iter()` | Yields `(Id<K>, &V)` for populated slots |

## Comparison

| | IdVec\<T\> | IdMap\<K,V\> |
|---|---|---|
| Value type | Stores `T` directly | Stores `V` with `K` as key |
| Slot guarantee | All slots are `T` type | Slots are `Option<V>` |
| Double-assign guard | Debug mode only (`#[cfg(debug_assertions)]`) | None |
| Usage | Expression pools, module list | Lookup tables |

## Safety Note

`IdVec::get` calls `.unwrap()` on `Option<T>` — in release builds without the debug-assign assertion, an unfilled slot still panics (from `unwrap` on `None`), just with a less descriptive message. The debug/release difference is diagnostic quality, not soundness.

`IdMap<K,V>` has no double-insertion protection at all — `insert` resizes-and-overwrites silently.

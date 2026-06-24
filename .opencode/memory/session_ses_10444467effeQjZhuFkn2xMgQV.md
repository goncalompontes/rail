<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Extend the name resolver in the rail compiler at /home/pontes/rail to produce typed `DefKind` identifiers alongside the existing `ResolvedDef` map.

## File: `rail-core/src/semantic/resolution.rs`

### Current state

The `Resolver` has:
- `resolve_program` / `resolve`: walk the AST and populate `resolutions: HashMap<NodeId, ResolvedDef>`
- `collect_export_defs`: returns `HashMap<Spur, ResolvedDef>` for module exports

### Changes

### 1. Add ProcId/BindingId generators to Resolver

Add fields to `Resolver` struct:
```rust
/// Counter for assigning unique ProcIds.
next_proc_id: u32,
/// Counter for assigning unique BindingIds.
next_binding_id: u32,
```

Initialize both to 0 in `Resolver::new`.

Add allocation methods:
```rust
fn alloc_proc_id(&mut self) -> ProcId {
    let id = self.next_proc_id;
    self.next_proc_id += 1;
    // SlotMap keys need to be created via SlotMap::insert, not from raw u32.
    // Since ProcId is a slotmap new_key_type, we need a different approach.
}
```

Actually, `ProcId` is a slotmap `new_key_type!` — these keys are created by `SlotMap::insert()`, not by raw `u32`. The typical approach is:

Option A: Use the `SlotMap::insert` directly during type checking (Wave 3), not during resolution. The resolver produces `HashMap<NodeId, DefKind>` where `DefKind::Proc(ProcId)` — but ProcId needs a slotmap.

Option B: Use a separate simple u32 counter for resolution-phase IDs, then map them to slotmap keys during HIR production.

Wait — looking at this more carefully, `new_key_type!` from slotmap creates keys that are created when you insert into a SlotMap. You can't create a ProcId out of thin air — you need a SlotMap. But we want the resolver to assign ProcIds.

Solution: Use a dummy SlotMap just for ID generation, or use `ProcId::from_raw(n)` which is available through the `Idx` trait that `new_key_type!` implements.

Let me check: `new_key_type! { pub struct ProcId; }` generates:
- `impl slotmap::Key for ProcId`
- `impl slotmap::Idx for ProcId { fn from_raw(n) -> Self; fn index(self) -> usize; }`

So `ProcId::from_raw(n)` should work to create a key without a slotmap.

```rust
impl Resolver {
    fn alloc_proc_id(&mut self) -> ProcId {
        let id = self.next_proc_id;
        self.next_proc_id += 1;
        ProcId::from_raw(id as usize)
    }
    
    fn alloc_binding_id(&mut self) -> BindingId {
        let id = self.next_binding_id;
        self.next_binding_id += 1;
        BindingId::from_raw(id as usize)
    }
}
```

### 2. Add typed_defs output to Resolver

Add to `Resolver` struct:
```rust
/// Maps NodeId use-sites to their typed definition IDs.
typed_defs: HashMap<NodeId, DefKind>,
```

Initialize `typed_defs: HashMap::new()` in `new()`.

### 3. Populate typed_defs during resolution

In the resolution pass, when visiting definitions, assign IDs and record them:

In `collect_declared_types` or during the item-walking phase, when we encounter:
- `ProgramItem::Proc(proc)`: call `alloc_proc_id()`, insert into `typed_defs` keyed by `proc.id` (the definition site)
- `ProgramItem::Binding(binding)` — when it's a `Const`: call `alloc_binding_id()`, insert into `typed_defs` keyed by `binding.id`
- `CompositeDef` and its fields: allocate DefIds for each

When resolving name references (path expressions), record the reference → DefKind mapping:
- In `resolve_path` or similar, when a name resolves to a Proc → record `typed_defs.insert(name_node_id, DefKind::Proc(proc_id))`
- When a name resolves to a Binding → record `DefKind::Binding(binding_id)`

### 4. Update resolve() return type

Change `resolve()` to return the `typed_defs` map alongside existing outputs:

```rust
pub fn resolve<'bump>(
    &mut self,
    program: &'bump Program<'bump>,
    source_dir: &Path,
    arena: &'bump Bump,
) -> (
    HashMap<NodeId, ResolvedDef>,
    HashMap<PathBuf, ModuleData<'bump>>,
    Vec<ResolutionError>,
    HashMap<NodeId, DefKind>,  // NEW: typed definitions
) {
    self.resolve_program(program, source_dir, arena);
    (
        std::mem::take(&mut self.resolutions),
        std::mem::take(&mut self.modules),
        std::mem::take(&mut self.errors),
        std::mem::take(&mut self.typed_defs),  // NEW
    )
}
```

### 5. Update call sites for resolve()

Update `resolution.rs` test helpers that call `resolve()` to destructure the new return value.

Update `session.rs` where `Resolver::resolve()` is called to destructure and pass `typed_defs` forward.

### 6. Import the new types

Add to imports:
```rust
use crate::semantic::ir::{DefKind, ProcId, BindingId};
```

## Verify

```bash
cargo build -p rail-core 2>&1
```

Build must succeed. Return the output.

---

ASSISTANT:
I'll start by reading the key files to understand the current structure before making changes.

---

ASSISTANT:
Now let me read the critical implementation methods I need to modify.

---

ASSISTANT:
Let me check the AST types to understand BindingDecl and ProcDef structures.

---

ASSISTANT:
Now I have a clear picture. Let me implement the changes.

Here's my plan:
1. Add `DefKind`, `ProcId`, `BindingId` import to resolution.rs
2. Add `next_proc_id`, `next_binding_id`, `typed_defs` fields to `Resolver`
3. Initialize them in `new()`
4. Add `alloc_proc_id()` and `alloc_binding_id()` methods
5. Populate `typed_defs` in `resolve_proc`, `resolve_binding`, and in `push_module_ribs` for composites
6. Populate use-site `typed_defs` in `resolve_path`, `resolve_type`, `resolve_value_ref`, `resolve_state_ref`
7. Update `resolve()` return type to include `typed_defs`
8. Update `resolve_source` test helper
9. Update `session.rs` call site

Let me start with the edits.

---

ASSISTANT:
Now add the new fields to `Resolver`:

---

ASSISTANT:
Now update `new()` to initialize the new fields:

---

ASSISTANT:
Now add the `alloc_proc_id` and `alloc_binding_id` methods. I'll add them right after the `resolve()` method and before the phase 1 section:

---

ASSISTANT:
Now update `resolve_proc` to allocate a `ProcId` and record it in `typed_defs`:

---

ASSISTANT:
Now update `resolve_binding` to allocate a `BindingId` for the definition:

---

ASSISTANT:
Now I need to handle cross-references properly. Since `resolve_item` processes items in order, forward references (proc A calls proc B defined later) need pre-allocated `typed_defs` entries. I'll add a pre-allocation pass in `resolve_program`:

---

ASSISTANT:
Since the pre-pass in `resolve_program` already allocates for top-level items, I need to make `resolve_proc` and `resolve_binding` only allocate for nested items (not already allocated). Let me update them to use a conditional allocation pattern:

---

ASSISTANT:
Let me check if `NodeId` is `Copy`:

---

ASSISTANT:
The `entry()` API would cause borrow conflicts since the closure captures `&mut self`. Let me use a conditional check instead:

---

ASSISTANT:
Now update `resolve_binding` similarly:

---

ASSISTANT:
I also need to handle block-level `let` bindings in `resolve_stmt`. These need `BindingId` allocation and `typed_defs` entries:

---

ASSISTANT:
Now I need to add a helper that resolves a `ResolvedDef` to a `DefKind` by looking up the definition node's entry in `typed_defs`. This is used when resolving name references to record the typed def at use-sites:

---

ASSISTANT:
Now update `resolve_type`, `resolve_value_ref`, and `resolve_state_ref`:

---

ASSISTANT:
Now update the test helper `resolve_source` to destructure the 4-tuple:

---

ASSISTANT:
Now update all test functions that call `resolve_source`:

---

ASSISTANT:
Now update the `_` destructuring patterns:

---

ASSISTANT:
Let me check the semantic mod.rs to make sure `ir` is publicly accessible:

---

ASSISTANT:
Good, `ir` is publicly accessible. Now update `session.rs` to handle the new 4-tuple return and pass `typed_defs` through `CompileOutput`:

---

ASSISTANT:
Add `typed_defs` to `CompileOutput`:

---

ASSISTANT:
Now update `compile()` to destructure the 4-tuple:

---

ASSISTANT:
Update the `CompileOutput` construction:

---

ASSISTANT:
Let me check for any other callers of `resolve()` that need updating:

---

ASSISTANT:
There are 3 more call sites. Let me read and update them:

---

ASSISTANT:
Now let me build and verify:

---

ASSISTANT:
The slotmap keys can't be created from raw values — they require actual `SlotMap::insert()`. I'll use a dummy slotmap for ID generation instead:

---

ASSISTANT:
Now update the `Resolver` struct to use slotmaps:

---

ASSISTANT:
Build succeeds. Let me run the tests:

---

ASSISTANT:
All 252 tests pass. Let me verify the CLI crate still builds:

---

ASSISTANT:
Full build succeeds. Let me do a final review of the changes:

---

ASSISTANT:
No prior commits in this repo — all files are new. Here's the summary of changes.

---

## Summary

### Files changed

**`rail-core/src/semantic/resolution.rs`** — main resolver changes:
- Added imports: `SlotMap` from `slotmap`, `DefId` from `semantic::ir`
- Added fields to `Resolver`: `proc_ids: SlotMap<ProcId, ()>`, `binding_ids: SlotMap<BindingId, ()>`, `def_ids: SlotMap<DefId, ()>`, `typed_defs: HashMap<NodeId, DefKind>`
- Initialized new fields in `Resolver::new()`
- Added `alloc_proc_id()`, `alloc_binding_id()`, `alloc_def_id()` methods (using `SlotMap::insert(())`)
- Updated `resolve()` return type to 4-tuple, adding `HashMap<NodeId, DefKind>`
- Added `alloc_typed_defs()` pre-pass in `resolve_program()` — allocates typed IDs for all top-level definitions before body resolution (enables forward references)
- Added `resolved_def_to_kind()` helper — converts `ResolvedDef` → `Option<DefKind>` by looking up the definition node in `typed_defs`

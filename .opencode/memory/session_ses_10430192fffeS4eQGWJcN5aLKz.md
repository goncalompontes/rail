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
Update MIR to use typed `ProcId` keys and `ProcId` callee in the rail compiler at /home/pontes/rail.

## Changes needed

### 1. MirProgram.procs — SlotMap<ProcId, Cfg>

In `rail-core/src/optimizer/mir.rs`, change:
```rust
pub struct MirProgram<'tcx> {
    pub procs: HashMap<Spur, Cfg<'tcx>>,
    pub startup: Option<Cfg<'tcx>>,
}
```
To:
```rust
pub struct MirProgram<'tcx> {
    pub procs: SlotMap<ProcId, Cfg<'tcx>>,
    pub proc_names: HashMap<ProcId, Spur>,  // for display/debug
    pub startup: Option<Cfg<'tcx>>,
}
```

Add import: `use crate::semantic::ir::ProcId;`

### 2. Op::Call — ProcId callee

Change:
```rust
pub enum Op<'tcx> {
    ...
    /// `dst = callee(args...)`
    Call {
        callee: Spur,
        args: Vec<Value<'tcx>>,
    },
    ...
}
```
To:
```rust
pub enum Op<'tcx> {
    ...
    Call {
        callee: ProcId,
        args: Vec<Value<'tcx>>,
    },
    ...
}
```

### 3. MirLower — consume ProcTable, produce ProcId keys

In `MirLower`:
- `lower()` takes `&HirProgram<'tcx>` and produces `MirProgram<'tcx>` with SlotMap keys
- For each proc in `hir.proc_table`, create a Cfg and insert into `mir.procs`
- Maintain a mapping from ProcId in the type checker to the mirror ProcId in MIR
- Actually, the MIR SlotMap is separate from the type checker's ProcTable SlotMap. So we need to map ProcIds.

Better approach: Keep the same ProcId. When the MIR lowerer iterates `hir.proc_table`, it creates a Cfg and inserts it into `mir.procs` using the same ProcId:
```rust
// In MirLower::lower():
for (proc_id, proc_data) in mir.proc_table.iter() {
    let cfg = self.lower_to_cfg(proc_id, proc_data);
    mir_procs.insert(proc_id, cfg);  // same ProcId!
    mir_names.insert(proc_id, proc_data.name);
}
```

But SlotMap keys are only created via `SlotMap::insert()`. If the ProcId comes from a different SlotMap (the type checker's), we can't just "use the same key" in a new SlotMap — that's unsafe.

Solution: Use the same SlotMap! Pass `&mut ProcTable` to the MIR lowerer and add Cfg data directly to the ProcTable, or have MirLower return a separate SlotMap<ProcId, Cfg> using the same keys.

Actually, looking at how slotmap works: `SlotMap::insert()` returns a new key. There's no way to create a key with a specific value — the key generation is internal. So we CAN'T reuse ProcIds across different SlotMaps.

Option A: Add a `cfg: Option<Cfg<'tcx>>` field to `ProcData` and store the MIR there.
Option B: Have MIR use a `HashMap<ProcId, Cfg>` instead of SlotMap.
Option C: Build a `Vec<(ProcId, Cfg)>` and let the MIR SlotMap generate new keys, with a translation map.

Actually, the simplest approach: the MIR uses `HashMap<ProcId, Cfg<'tcx>>` (since ProcId is already a hashable key), not SlotMap. The point is type safety (ProcId vs Spur), not the storage mechanism.

Let me use:
```rust
pub struct MirProgram<'tcx> {
    pub procs: HashMap<ProcId, Cfg<'tcx>>,
    pub startup: Option<Cfg<'tcx>>,
}
```

And for `Call`:
```rust
Op::Call {
    callee: ProcId,
    args: Vec<Value<'tcx>>,
}
```

Where ProcIds come from the HIR's DefKind::Proc(id) during lowering.

### 4. Update MirLower::lower_item and lower_expr

In `lower_expr`, the `HirExprKind::Call { callee, args }` arm:
```rust
HirExprKind::Call { callee, args } => {
    // Extract ProcId from callee expression
    let callee_id = match &hir.hir_exprs[callee].kind {
        HirExprKind::Path(DefKind::Proc(proc_id), _) => *proc_id,
        _ => return Err(LowerError::IndirectCall),
    };
    let arg_vals = ...;
    let dst = self.alloc_temp();
    push Instruction { dst, op: Op::Call { callee: callee_id, args: arg_vals } };
    Ok(Value::Temp(dst, expr.ty))
}
```

Wait — the HIR was restructured. The callee is now a `Box<HirExpr<'tcx>>`:
```rust
HirExprKind::Call { callee: Box<HirExpr<'tcx>>, args: Vec<HirExpr<'tcx>> }
```

So:
```rust
HirExprKind::Call { callee, args } => {
    let callee_id = match &callee.kind {
        HirExprKind::Path(DefKind::Proc(proc_id), _) => *proc_id,
        _ => return Err(LowerError::IndirectCall),
    };
    ...
}
```

### 5. Update CallGraph and optimizer passes (Wave 6 combined)

Update `CallGraph.calls: HashMap<Spur, HashSet<Spur>>` → `HashMap<ProcId, HashSet<ProcId>>`.

Update `dce_program`, `fold_constants_ip`, `inline_const_calls` to use `ProcId`.

### 6. Update tests

All test helpers that construct MirProgram with procs: `HashMap<Spur, Cfg>` → `HashMap<ProcId, Cfg>`.
Test helpers that access `mir.procs.get(&name)` → need to find ProcId by name instead.

### 7. Update all Op::Call pattern matches

Search for all `Op::Call { callee, .. }` or similar patterns and update the destructuring.

## Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All 252 tests must pass. Return the output.

---

ASSISTANT:
I'll start by reading the key files to understand the current structure before making changes.

---

ASSISTANT:
Let me read the remaining relevant files to understand the full picture.

---

ASSISTANT:
Now let me check the HIR definition to understand the Path variant:

---

ASSISTANT:
Now I have a clear picture. Let me make all the changes systematically. I'll start with `mir.rs`.

**Step 1: Update `mir.rs`** — Add import, change `Op::Call`, `MirProgram`, lowerer, and tests.

---

ASSISTANT:
The dummy key approach is a bit clunky. Let me add a `binding_ids` SlotMap to `MirLower` for clean key generation for bindings.

---

ASSISTANT:
Now update the tests. Let me read the test section:

---

ASSISTANT:
Now I need to update all the tests. Let me add a test helper for finding ProcId by name, and update all affected tests.

---

ASSISTANT:
Now update the tests that use `mir.procs.iter().next()` or lookup by name:

---

ASSISTANT:
Now update the negative test that constructs `Op::Call` directly with a Spur callee:

---

ASSISTANT:
**Step 2: Update `passes/mod.rs`** — Add ProcId, update CallGraph, OptimizeError, etc.

---

ASSISTANT:
Now update `optimize_program` — it references `dce::dce_program` which I'll update next. The code itself should infer types from the other changes.

**Step 3: Update `passes/dce.rs`** — ProcId keys and entry-point detection.

---

ASSISTANT:
Now update the DCE tests. These construct `MirProgram` directly with `Op::Call` using Spur callees and `HashMap<Spur, Cfg>` for procs.

---

ASSISTANT:
Now update the DCE tests that construct `MirProgram` directly:

---

ASSISTANT:
Also update the intra-procedural DCE test that constructs `Op::Call` with a Spur:

---

ASSISTANT:
**Step 4: Update `passes/ip.rs`** — change Spur to ProcId.

---

ASSISTANT:
Now update the IP tests — they construct `MirProgram` directly with Spur-based keys:

---

ASSISTANT:
**Step 5: Update tests in `passes/mod.rs`** — these construct `MirProgram` and `CallGraph` directly:

---

ASSISTANT:
Now update the topological sort and reachability tests:

---

ASSISTANT:
Now update the `optimize_program` tests:

---

ASSISTANT:
Now let me check if there are any other files that reference these changed types:

---

ASSISTANT:
Good — all references are within the optimizer module. Let me build to check for errors:

---

ASSISTANT:
Build passes. Now let me run the tests:

---

ASSISTANT:
All 252 tests pass. Let me also verify the full workspace build:

---

ASSISTANT:
Full workspace builds cleanly. Here's a summary of all changes:

## Changes Made

### 1. `rail-core/src/optimizer/mir.rs` — Core MIR types and lowering

- **`ProcId` import**: Added `use crate::semantic::ir::{DefKind, ProcId};` (replaced `Spur`-only access through `semantic::hir`)
- **`Op::Call`**: Changed `callee: Spur` → `callee: ProcId` (typed procedure identifier)
- **`MirProgram`**: Changed `procs: HashMap<Spur, Cfg>` → `procs: HashMap<ProcId, Cfg>`, added `proc_names: HashMap<ProcId, Spur>` for display/debug/entry-point detection
- **`MirLower`**: Added `binding_ids: slotmap::SlotMap<ProcId, ()>` field to generate unique ProcId keys for bindings (which don't have native ProcIds from the type checker). `lower()` now inserts (proc_id, cfg) pairs from `hir.proc_table.iter()` into `mir.procs`
- **`lower_expr` Call arm**: Extracts `ProcId` from `DefKind::Proc(proc_id)` instead of using the Spur name
- **Tests**: Added `find_proc()` helper to look up ProcId by name via `proc_names`. Updated all MirProgram constructions and assertions to use ProcId

### 2. `rail-core/src/optimizer/passes/mod.rs` — CallGraph and optimizer

- **`ProcId` import** replaces `lasso::Spur`
- **`CallGraph`**: `calls`/`called_by` maps changed `HashMap<Spur, HashSet<Spur>>` → `HashMap<ProcId, HashSet<ProcId>>`
- **`topological_sort()`** returns `Result<Vec<ProcId>, Vec<ProcId>>`
- **`reachable_from()`** takes `ProcId`
- **`OptimizeError::RecursionLimit`** carries `Vec<ProcId>` instead of `Vec<Spur>`
- **Tests**: All MirProgram constructions updated with ProcId keys via `make_ids()` helper

### 3. `rail-core/src/optimizer/passes/ip.rs` — IP constant folding

- **`ProcId` import** replaces `lasso::Spur`
- **`fold_constants_ip`**: parameter `&[ProcId]`, returns `HashMap<ProcId, Option<Literal>>`
- **`inline_const_calls`**: second parameter `&HashMap<ProcId, Option<Literal>, S>`
- **Tests**: All MirProgram/Op::Call constructions updated with ProcId

### 4. `rail-core/src/optimizer/passes/dce.rs` — Dead code elimination

- **`ProcId` import** replaces `lasso::Spur`
- **`dce_program`**: Entry-point detection now iterates `mir.proc_names` instead of using `interner::resolve` on HashMap keys. Also cleans up `mir.proc_names` after removing unreachable procs
- **Tests**: All MirProgram/Op::Call constructions updated with ProcId

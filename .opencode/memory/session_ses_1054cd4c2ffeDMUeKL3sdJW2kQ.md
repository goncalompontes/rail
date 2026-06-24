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
Convert MirLower to return Result instead of panicking on invariants in the rail compiler at /home/pontes/rail.

## File: `rail-core/src/optimizer/mir.rs`

### 1. Add a LowerError type

Define a LowerError type for MIR lowering failures:

```rust
/// Errors that can occur during MIR lowering.
#[derive(Debug)]
pub enum LowerError {
    /// A name reference could not be resolved to a local binding.
    UnresolvedName(Spur),
    /// An indirect call (callee is not a direct path) was encountered.
    IndirectCall,
}

impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LowerError::UnresolvedName(name) => {
                write!(f, "unresolved name `{}` in MIR lowering", crate::interner::resolve(*name))
            }
            LowerError::IndirectCall => {
                write!(f, "indirect calls not supported in MIR lowering")
            }
        }
    }
}

impl std::error::Error for LowerError {}
```

### 2. Change MirLower method signatures

Change all lowering methods from returning values directly to returning `Result<..., LowerError>`:

```rust
pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> Result<MirProgram<'tcx>, LowerError>;
fn lower_item(&mut self, item: &HirItem<'tcx>) -> Result<ItemResult<'tcx>, LowerError>;
fn lower_block(&mut self, block: &HirBlock<'tcx>, cfg: &mut Cfg<'tcx>, current_block: &mut BlockId) -> Result<Option<Value<'tcx>>, LowerError>;
fn lower_expr(&mut self, expr: &HirExpr<'tcx>, cfg: &mut Cfg<'tcx>, current_block: &mut BlockId) -> Result<Value<'tcx>, LowerError>;
fn lower_if(&mut self, ...) -> Result<Value<'tcx>, LowerError>;
fn ensure_temp(&mut self, ...) -> TempId;  // This one is infallible — keep as-is
```

### 3. Replace panic/expect with Err

Line ~329 (Path lookup):
```rust
// Before:
let src = self.locals.get(name).copied()
    .expect("all names resolved in type-checked HIR; qed");

// After:
let src = self.locals.get(name).copied()
    .ok_or(LowerError::UnresolvedName(*name))?;
```

Line ~387 (Call callee):
```rust
// Before:
_ => panic!("all calls have direct callees in type-checked HIR; qed"),

// After:
_ => return Err(LowerError::IndirectCall),
```

### 4. Update all call sites

Every place that calls `self.lower_expr(...)`, `self.lower_block(...)`, `self.lower_if(...)`, or `self.lower_item(...)` needs to handle the Result. Use `?` for propagation.

In `lower()`:
```rust
pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> Result<MirProgram<'tcx>, LowerError> {
    let mut procs = HashMap::new();
    let mut startup = None;
    for item in &hir.items {
        match self.lower_item(item)? {
            ItemResult::Proc(name, cfg) => { procs.insert(name, cfg); }
            ItemResult::Startup(cfg) => { startup = Some(cfg); }
        }
    }
    Ok(MirProgram { procs, startup })
}
```

In `lower_expr` for Lit — this is infallible:
```rust
HirExprKind::Lit(lit) => Ok(Value::Const(lit.clone())),
```

In `lower_expr` for Binary — propagate errors:
```rust
let lhs_val = self.lower_expr(lhs, cfg, current_block)?;
let rhs_val = self.lower_expr(rhs, cfg, current_block)?;
```

### 5. Update test helper

In `lower_to_mir` test helper, change from:
```rust
let mut lower = MirLower::new();
lower.lower(&hir)
```
To:
```rust
let mut lower = MirLower::new();
lower.lower(&hir).expect("MIR lowering failed")
```

Also update the `lower_to_mir` return type if needed — it should still return `MirProgram<'static>`.

### 6. Update MirLower::new() cleanup

If MirLower no longer needs the `_phantom` field (it shouldn't since `'tcx` is on the struct from LowerError), remove it. But keep it if LowerError doesn't use 'tcx.

Since LowerError doesn't carry any Ty references, MirLower might not need 'tcx anymore. If the LowerError type is clean, you can remove the PhantomData and the 'tcx parameter from MirLower entirely.

Actually, MirLower::lower() takes `&HirProgram<'tcx>` — so the `'tcx` lifetime IS needed. Keep PhantomData.

### Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All tests must pass. Return the output.

---

ASSISTANT:
Let me first check for external references to `MirLower` to understand the impact.

---

ASSISTANT:
Good — `MirLower` is only used within `mir.rs` itself. Now let me verify the interner's `resolve` function exists:

---

ASSISTANT:
Now I'll implement all the changes. I'll make surgical edits to the file.

**Edit 1: Add `LowerError` enum after `MirProgram`**

---

ASSISTANT:
Now let me do the remaining edits. Let me change the `lower()` method first:

---

ASSISTANT:
Now let me read the current state of `lower_expr` and `lower_if` to get exact content for hash-edit:

---

ASSISTANT:
Now let me replace `lower_expr` and `lower_if` with their `Result`-returning versions. First the `lower_expr` signature and body:

---

ASSISTANT:
Now update the test helper `lower_to_mir`:

---

ASSISTANT:
Now let me build and test:

---

ASSISTANT:
Build passes. Now run tests:

---

ASSISTANT:
All 172 tests pass, 0 failures. Let me also quickly verify clippy is clean:

---

ASSISTANT:
Clean clippy too. Let me verify the final state of the changed methods:

---

ASSISTANT:
All changes are complete. The remaining panic/expect calls are only in test code and `MirVerify`, not in `MirLower`'s lowering methods. Let me mark the task complete:

---

ASSISTANT:
Let me record this change in memory:

---

ASSISTANT:
Done. Here's a summary of the changes:

## Files changed

**`rail-core/src/optimizer/mir.rs`** — 1276 lines (same length, surgical changes)

### What was done:

1. **Added `LowerError` enum** with two variants:
   - `UnresolvedName(Spur)` — replaces the `expect()` on Path lookup
   - `IndirectCall` — replaces the `panic!()` on non-direct callee

2. **Changed all 5 lowering method signatures** from direct return to `Result<..., LowerError>`:
   - `lower()` → `Result<MirProgram<'tcx>, LowerError>`
   - `lower_item()` → `Result<ItemResult<'tcx>, LowerError>`
   - `lower_block()` → `Result<Option<Value<'tcx>>, LowerError>`
   - `lower_expr()` → `Result<Value<'tcx>, LowerError>`
   - `lower_if()` → `Result<Value<'tcx>, LowerError>`
   - `ensure_temp()` stays infallible

3. **Replaced panics:**
   - Line ~329: `expect("all names resolved...")` → `ok_or(LowerError::UnresolvedName(*name))?`
   - Line ~387: `panic!("all calls have direct callees...")` → `return Err(LowerError::IndirectCall)`

4. **Added `?` propagation** at all recursive call sites in the lowering methods

5. **Updated `lower_to_mir` test helper** to use `.expect("MIR lowering failed")`

### Verification:
- `cargo build -p rail-core` — clean
- `cargo test -p rail-core` — 172 passed, 0 failed, 7 ignored (same as before)
- `cargo clippy -p rail-core -- -D warnings` — clean
</conversation_update>

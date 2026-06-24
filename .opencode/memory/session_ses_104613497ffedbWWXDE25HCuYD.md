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
Fix naming convention violations in the rail compiler at /home/pontes/rail.

## Fix 1: as_file_path → to_file_path (C-CONV)

These return a new `PathBuf` (allocating), so they should use `to_` prefix not `as_`.

### In `rail-core/src/ast.rs`:

1. Find `PathIdent::as_file_path(&self) -> PathBuf` and rename to `to_file_path`:
```rust
pub fn to_file_path(&self) -> PathBuf {
```

2. Find `ImportDecl::as_file_path(&self) -> PathBuf` and rename to `to_file_path`:
```rust
pub fn to_file_path(&self) -> PathBuf {
```

### In `rail-core/src/semantic/resolution.rs`:
Find the call site (probably `item.as_file_path()`) and update to `item.to_file_path()`.

Search for all references to `as_file_path` across the codebase:
```bash
grep -rn 'as_file_path' rail-core/src/
```

Then update each call site to use `to_file_path`.

## Fix 2: get_type → value_type, get_type_of_op → op_result_type (C-GETTER)

### In `rail-core/src/optimizer/mir.rs`:

Rename `get_type` to `value_type` and `get_type_of_op` to `op_result_type`:

```rust
fn value_type<'tcx>(&self, val: &Value<'tcx>) -> Option<&'tcx TyKind<'tcx>> {
```

```rust
fn op_result_type<'tcx>(&self, op: &Op<'tcx>) -> Option<Ty<'tcx>> {
```

Search for all references to these methods and update them.

## Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All tests must pass. Return the output.

---

ASSISTANT:
Let me read the relevant sections of each file I need to edit.

---

ASSISTANT:
Now I'll apply all the edits. There are 8 source files changes needed across 3 files.

---

ASSISTANT:
Now update all internal references to the renamed methods.

---

ASSISTANT:
Good. Let me verify no stale references remain and then build.

---

ASSISTANT:
No stale references. Now build and test.

---

ASSISTANT:
Build succeeds, all 252 tests pass (7 pre-existing ignored). Here's the summary:

## Changes Made

### Fix 1: `as_file_path` → `to_file_path` (C-CONV)

| File | Line | Change |
|------|------|--------|
| `rail-core/src/ast.rs:262` | `PathIdent::as_file_path` → `PathIdent::to_file_path` | Method definition |
| `rail-core/src/ast.rs:347` | `ImportDecl::as_file_path` → `ImportDecl::to_file_path` | Method definition |
| `rail-core/src/ast.rs:350` | `path.as_file_path()` → `path.to_file_path()` | Internal call in `ImportDecl::to_file_path` |
| `rail-core/src/semantic/resolution.rs:247` | `import.as_file_path()` → `import.to_file_path()` | Call site (x2 — also line 384) |

### Fix 2: `get_type` → `value_type`, `get_type_of_op` → `op_result_type` (C-GETTER)

| File | Line | Change |
|------|------|--------|
| `rail-core/src/optimizer/mir.rs:606` | `fn get_type` → `fn value_type` | Method definition |
| `rail-core/src/optimizer/mir.rs:620` | `fn get_type_of_op` → `fn op_result_type` | Method definition |
| `rail-core/src/optimizer/mir.rs:622-729` | `Self::get_type(` → `Self::value_type(` | 6 call sites |
| `rail-core/src/optimizer/mir.rs:669` | `Self::get_type_of_op(` → `Self::op_result_type(` | 1 call site |
| `rail-core/src/optimizer/mir.rs:661` | Comment updated to match | 1 doc comment |
</conversation_update>

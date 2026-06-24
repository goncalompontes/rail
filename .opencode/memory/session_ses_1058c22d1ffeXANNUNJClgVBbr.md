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
Add `Never` variant to TyKind and fix Unit display in the rail compiler at /home/pontes/rail.

## File: `rail-core/src/semantic/type_check.rs`

### 1. Add Never to TyKind enum

Add `Never` after `Unit`:
```rust
pub enum TyKind<'tcx> {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Never,
    Unknown,
    FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> },
    Composite(Spur),
}
```

### 2. Fix Unit Display — change "Void" to "Unit"

Line 64 currently has:
```rust
TyKind::Unit => write!(f, "Void"),
```
Change to:
```rust
TyKind::Unit => write!(f, "Unit"),
```

### 3. Add Never Display arm

```rust
TyKind::Never => write!(f, "Never"),
```

### 4. Update hash_tykind for Never

In the `hash_tykind` function, add `TyKind::Never` to the catch-all (`_ => {}`) — it has no data to hash, so the discriminant is sufficient. Since Never has no fields, the existing `_ => {}` already handles it if you placed it in the right match. Verify it's covered.

### 5. Update resolve_type_to_ty if needed

Check if there's a `resolve_type_to_ty` method that maps type names to TyKind values. It probably doesn't need changes since Never is not a type annotation in Rail source — it's only used in MIR.

### Verify

```bash
cargo build -p rail-core 2>&1
```

Build must succeed. Return the output.

---

ASSISTANT:
I need to make several edits. Let me apply them all:

---

ASSISTANT:
Now let me apply all the edits:

---

ASSISTANT:
Good. Now let me update comments that mention "Void" to "Unit":

---

ASSISTANT:
Now let me verify all changes and build:

---

ASSISTANT:
Build succeeds. Let me also check if `Never` should be added to the `is_primitive` guard and if there are other match arms on `TyKind` across the codebase that need updating:

---

ASSISTANT:
Let me also check if the MIR optimizer has exhaustive matches on `TyKind`:

---

ASSISTANT:
All non-exhaustive, so no issues. Let me run the full test suite:

---

ASSISTANT:
All 160 tests pass, 7 pre-existing ignored tests (if-expressions, float/string literals not yet supported). Build succeeds cleanly.

Summary of changes to `/home/pontes/rail/rail-core/src/semantic/type_check.rs`:

1. **Added `Never` variant to `TyKind` enum** — inserted after `Unit`
2. **Fixed Unit Display** — changed `"Void"` → `"Unit"`
3. **Added `Never` Display arm** — `TyKind::Never => write!(f, "Never")`
4. **Updated `is_primitive` check** — added `TyKind::Never` to the field-access guard (defensive, consistent with other primitives)
5. **Updated comments** — changed two `Void` references to `Unit` in doc comments
6. **`hash_tykind`** — already handled by the `_ => {}` catch-all (no data to hash for Never)
</conversation_update>

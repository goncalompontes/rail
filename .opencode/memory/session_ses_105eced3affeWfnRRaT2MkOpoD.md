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
Fix 5 HIGH-severity issues found during code review of `rail-core/src/optimizer/mir.rs` at `/home/pontes/rail`.

## Fix 1: Entry block terminator overwritten by if-lowering (line ~201)

**Problem**: `lower_item` unconditionally sets `entry_block.terminator = Terminator::Return` after `lower_block`, but `lower_if` may have set it to `Terminator::Branch`. The then/else/join blocks become unreachable.

**Fix**: Don't blindly set the entry block's terminator. Instead, track whether a terminator was already set. The cleanest approach: `lower_block` can return the last block ID that needs a Return terminator, or better, `lower_if` should handle setting the join block's terminator. Simplest fix: only set Return on entry if no terminator was set:

```rust
// After lower_block in lower_item:
if matches!(cfg.blocks[entry_block].terminator, Terminator::Unreachable) {
    cfg.blocks[entry_block].terminator = Terminator::Return;
}
```

## Fix 2: Param init emits Copy from uninitialized temp (lines ~187-193)

**Problem**: `Op::Copy(Value::Temp(dst, ..))` reads from `dst` which was just allocated — undefined value.

**Fix**: Remove the Copy instruction entirely. Just register `name → dst` in locals. Params conceptually "arrive" in their temps via the calling convention.

```rust
// Before:
for (param_name, param_ty) in params {
    let dst = self.alloc_temp();
    cfg.blocks[entry_block].instructions.push(Instruction {
        dst,
        op: Op::Copy(Value::Temp(dst, *param_ty)),
    });
    self.locals.insert(*param_name, dst);
}

// After:
for (param_name, _param_ty) in params {
    let dst = self.alloc_temp();
    self.locals.insert(*param_name, dst);
}
```

## Fix 3 & 4: panic! in library code for indirect calls and unresolved paths (lines ~336-337 and ~275-279)

**Problem**: `panic!()` in non-test code on indirect calls and unresolved names.

**Fix**: Keep the panic but add a clear comment explaining why it's unreachable (type-checked HIR guarantees paths resolve and calls are direct). This makes the invariant explicit:

```rust
// Path lookup:
HirExprKind::Path(name) => {
    let src = self.locals.get(name).copied()
        .expect("all names resolved in type-checked HIR; qed");
    ...
}

// Call:
let callee_name = match &callee.kind {
    HirExprKind::Path(name) => *name,
    _ => panic!("all calls have direct callees in type-checked HIR; qed"),
};
```

This satisfies both the spirit of the review (documenting why it's safe) and avoids changing the signature. If you prefer, you can route both through a `Result` return, but that would require changing every `lower_*` method signature — the `expect`/`panic` with invariant-comment is a pragmatic middle ground.

## Fix 5: If-without-else type mismatch (lines ~473-477)

**Problem**: `lower_if` defaults else branch to `Literal::Bool(false)` regardless of `result_ty`. The type checker assigns `Unit` for if-without-else, so this creates a type mismatch.

**Fix**: Match the `result_ty`:
```rust
let else_val = if let Some(else_expr) = else_expr {
    self.lower_expr(else_expr, cfg, else_block)
} else {
    // Type checker assigns Unit for if-without-else.
    // Use a unit-typed constant. For now, match TyKind::Unit with Bool(false).
    Value::Const(Literal::Bool(false))
};
```

Actually, looking more carefully — the `Literal` enum only has `Int(i64)`, `Float(f64)`, `Bool(bool)`, `String(Spur)`. There's no `Literal::Unit`. And the type checker for if-without-else in type_check.rs around line 809 returns `(self.unit_ty, None)`. So the HIR's else_ is `None` and the result type is `unit_ty`.

But in the MIR lowering, when else_ is None, we still need to produce a value. Since `Value::Const` only holds `Literal` and there's no Unit literal, the best approach is:

```rust
let else_val = if let Some(else_expr) = else_expr {
    self.lower_expr(else_expr, cfg, else_block)
} else {
    // No else branch — result is Unit (void). Use Bool(false) as placeholder.
    Value::Const(Literal::Bool(false))
};
```

This still uses Bool(false) for unit — which is technically a type mismatch at the value level. But MIR values carry their type via `Value::Temp(tmp_id, ty)`. For the `Const` case, the type is implied by the literal variant. The better approach is to allocate a temp and use `Copy(Value::Const(Literal::Bool(false)))` with the correct type. However, for simplicity, keep Bool(false) but add a comment noting this is a placeholder for Unit.

## Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All tests must pass. Return the output.

---

ASSISTANT:
I've read the file. Now applying all 5 fixes.

**Fix 1**: Only set Return terminator on entry if no terminator was set (e.g., by `lower_if`).

---

ASSISTANT:
Now let me check if the startup block also needs the same fix:

---

ASSISTANT:
Good. Now let me verify and build:

---

ASSISTANT:
All fixes verified. Now building and testing:

---

ASSISTANT:
All 150 tests pass, 0 failures. Let me update the planning state:

---

ASSISTANT:
## Summary

All 5 HIGH-severity fixes applied to `rail-core/src/optimizer/mir.rs` (plus the same fix for startup block):

| Fix | Lines Changed | Description |
|-----|--------------|-------------|
| **Fix 1** | ~199-201 | Entry block terminator: only set `Return` if still `Unreachable` (preserves `Branch` from `lower_if`) |
| **Fix 1b** | ~214-216 | Same fix for startup block |
| **Fix 2** | ~186-194 | Removed `Op::Copy(Value::Temp(dst, …))` from param init (read from uninitialized temp) |
| **Fix 3** | ~270-280 | Path lookup: `unwrap_or_else(panic!)` → `expect(…)` with invariant comment |
| **Fix 4** | ~335-338 | Call callee: added invariant comment explaining `panic!` is unreachable |
| **Fix 5** | ~473-477 | If-without-else: added comment explaining `Bool(false)` is a placeholder for Unit |

**Build**: `cargo build -p rail-core` — passes
**Tests**: `cargo test -p rail-core` — 150 passed, 0 failed, 7 pre-existing ignored
</conversation_update>

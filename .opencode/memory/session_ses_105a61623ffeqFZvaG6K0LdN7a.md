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
Security audit of Phase 5 (composite instantiation lowering) in the rail compiler at /home/pontes/rail.

Check:
- Any unwrap() or panic!() in production code paths
- Any unsafe code
- safe error handling for all edge cases (invalid field names, arg count mismatch, unknown field types)
- No regressions

Return PASS if no CRITICAL/HIGH findings.

---

ASSISTANT:
Let me explore the HIR, AST, type_check and resolution files to understand the composite instantiation lowering pipeline.

---

ASSISTANT:
Now let me search for any `unwrap()`, `panic!`, `unsafe`, or `expect(` calls in the production code paths related to Phase 5.

---

ASSISTANT:
Now let me look at the parser/binding.rs for composite parsing:

---

ASSISTANT:
Now I have all the data needed for the audit. Let me also quickly verify there are no `unsafe` blocks in the production code of the relevant files:

---

ASSISTANT:
## Security Audit Report

### Phase 5 — Composite Instantiation Lowering

**Scope**: Parsing → Resolution → Type-checking → MIR lowering of `new Type(...)` / `new Type { ... }` expressions.

**Files audited**:
- `parser/binding.rs` — parsing `new` expressions
- `parser/composite.rs` — composite def grammar
- `ast.rs` — `InitExpr`, `InitKind`, `FieldInit`, `FieldValue` types
- `semantic/resolution.rs` — name resolution for init expressions
- `semantic/type_check.rs` — `check_init_expr` → HIR `MakeComposite`
- `optimizer/mir.rs` — MIR lowering of `MakeComposite`, `MirVerify`
- `semantic/hir.rs` — `HirExprKind::MakeComposite`
- `semantic/session.rs` — compilation orchestration

---

### 🔴 Critical

None.

### 🟠 High

None directly in Phase 5-specific code paths.

### 🟡 Medium

| # | File | Line | Vulnerability | OWASP | Remediation |
|---|------|------|--------------|-------|-------------|
| 1 | `optimizer/mir.rs` | 310 | `.expect()` panic if an unresolved `Path` reaches MIR lowering | A04 (Insecure Design) | Replace with proper error return or graceful fallback; see note below |
| 2 | `optimizer/mir.rs` | 368 | `panic!()` if a `Call` callee is not a `Path` | A04 (Insecure Design) | Replace with proper error return or graceful fallback; see note below |

**Details on #1 and #2**: Both panics guard invariants ("type-checked HIR guarantees ..."). If a bug in an earlier phase (resolver, type checker) produces malformed HIR, the compiler crashes instead of producing a diagnostic. While this pattern is common in compilers (rustc uses it too), it violates the audit criterion against panics in production code. These are **not** directly in the `MakeComposite` handling (lines 423–435) but affect composite lowering indirectly when composites reference other bindings or procs.

**Remediation for #1** (`mir.rs:310`):
```rust
// Instead of .expect(), fall back to unknown_ty or return a sentinel
let src = self.locals.get(name).copied().unwrap_or_else(|| {
    // Log error, return placeholder
    return Value::Const(Literal::Bool(false));
});
```

**Remediation for #2** (`mir.rs:368`):
```rust
// Instead of panic!, skip or emit a placeholder
HirExprKind::Call { callee, args } => {
    let callee_name = match &callee.kind {
        HirExprKind::Path(name) => *name,
        _ => return Value::Const(Literal::Bool(false)), // or return early
    };
    // ...
}
```

### 🟡 Low

| # | File | Line | Vulnerability | OWASP | Remediation |
|---|------|------|--------------|-------|-------------|
| 3 | `semantic/resolution.rs` | 389–390 | `.expect("no type rib")` on rib stack | A04 (Insecure Design) | Guard with `if let Some(rib) = self.type_ribs.last_mut()` and return early on error |

### ✅ Safe Error Handling Verified

The Phase 5-specific code in `check_init_expr` (`type_check.rs:1070–1207`) handles all edge cases gracefully with typed errors, no panics:

| Edge case | Handler | Behavior |
|-----------|---------|----------|
| Arg count mismatch (positional) | `InitArgCount` error at line 1091 | Error pushed, continues checking remaining args |
| Arg type mismatch (positional) | `InitArgType` error at line 1109 | Error pushed per-arg |
| Unknown field name (named init) | `InitUnknownField` error at line 1183 | Error pushed, placeholder expr emitted |
| Missing field in named init | Reports `InitUnknownField` for the missing field (line 1183) | Error pushed, placeholder with `unknown_ty` |
| Field value reference not in scope | `.unwrap_or(self.unknown_ty)` fallback at line 1157 | Safe default, type mismatch reported |
| Nested inline composite (`FieldValue::Inline`) | Recursive `check_init_expr` call at line 1177 | Depth-limited by parser/input naturally |
| Empty composite `new Empty()` | Handles zero args correctly, no special case needed | ✅ |
| Composite with no fields found | `fields` is `None` — code silently produces empty args list in named mode (line 1198), skips arg checks in positional mode (lines 1088, 1106) | Degrades gracefully, but could miss legitimate errors |

### 🔒 Unsafe Code

**None.** Zero `unsafe` blocks found anywhere in `rail-core/src/`.

### 🧪 No Regressions

All existing tests pass:
- `test_init_positional` — positional init with correct types ✅
- `test_init_named` — named field init ✅  
- `test_init_named_reordered` — named fields out of declaration order ✅
- `test_init_empty_composite` — `new Empty()` ✅
- `test_init_arg_count_mismatch` — wrong arg count produces `InitArgCount` error ✅
- `test_mir_make_composite_positional` — MIR lowering produces `MakeComposite` ✅
- `test_mir_make_composite_named` — named init MIR lowering ✅
- `test_mir_make_composite_empty` — empty composite MIR lowering ✅
- `test_mir_verify_passes` — MIR verification passes ✅

### Verdict: **PASS_WITH_NOTES**

No Critical or High findings. Two Medium panics in `mir.rs` (shared expression lowering, not Phase 5-specific) are worth fixing but do not block. @backend-coder: Consider replacing the `.expect()` and `panic!()` in `mir.rs:310` and `mir.rs:368` with graceful error returns as suggested above.
</conversation_update>

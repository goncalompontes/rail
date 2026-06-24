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
Perform a code review of Phase 5 (composite instantiation lowering) in the rail compiler at /home/pontes/rail.

## Changed files

1. **`rail-core/src/semantic/hir.rs`** — added `HirItem::Binding { name, value }` and `HirExprKind::MakeComposite { ty, args }`
2. **`rail-core/src/semantic/type_check.rs`** — added `check_init_expr` method, `find_composite_fields` helper, 3 new TypeErrorKind variants (InitArgCount, InitArgType, InitUnknownField), wired BindingKind::Init into check_items
3. **`rail-core/src/optimizer/mir.rs`** — added `Op::MakeComposite { ty, args }`, MIR lowering for HirItem::Binding and HirExprKind::MakeComposite, `MirVerify` struct with verify() method

## Review criteria
- **Correctness**: Does check_init_expr correctly resolve named→positional field order? Does it validate arg counts and types?
- **Completeness**: Are all InitKind variants handled? (Positional, Named, Ref, Inline)
- **MIR lowering**: Is Op::MakeComposite emitted correctly? Does MirVerify catch real issues?
- **Error handling**: Are type errors properly reported (not panics)?
- **Testing**: 160 tests pass (10 new) — are there gaps?
- **Patterns**: Does the code follow existing TypeChecker patterns?

Return PASS if no CRITICAL or HIGH findings, FAIL otherwise.

---

ASSISTANT:
I'll start by understanding the codebase structure and reading the changed files. Let me explore the relevant code.

---

ASSISTANT:
Let me read the three changed files in full to understand the changes.

---

ASSISTANT:
Let me continue reading the type_check.rs test section to see the new composite init tests.

---

ASSISTANT:
Let me also check the AST definitions for InitExpr/InitKind and the parser for InitKind variants, and look at how tests report.

---

ASSISTANT:
Now let me run the test suite to verify all tests pass.

---

ASSISTANT:
Let me check how the resolver handles InitExpr fields to understand the full picture.

---

ASSISTANT:
Now let me check the total test count more precisely to understand the new vs existing split.

---

ASSISTANT:
Now I have all the information needed for a thorough review. Let me compile the findings.

---

ASSISTANT:
Here is the code review report.

---

## Code Review Report

### 🔴 CRITICAL (must fix before merge)

None found.

### 🟠 HIGH (fix before merge)

None found.

### 🟡 MEDIUM (fix in follow-up)

| # | File | Line | Issue | Fix |
|---|------|------|-------|-----|
| 1 | `type_check.rs` | 1128-1205 | **Unknown field names silently accepted in named init.** The `Named` handler builds a `field_map` from user-supplied field names, then iterates only over expected (declared) fields. User-supplied field names that do not match any composite field are silently dropped — no error is emitted. For example, `new Point { x: 1, extra: 2 }` would compile with `extra` silently ignored and no validation error. | After the declaration-order loop, iterate over `field_map` entries and emit `InitUnknownField` for keys not found in `expected_fields`. |
| 2 | `type_check.rs` | 1181-1195 | **Misleading error message: `InitUnknownField` emitted when a required field is *missing*.** When an expected field is not found in `field_map`, the code reports `InitUnknownField { name }` which reads "unknown field `<name>`". This is wrong — the field IS known, it was simply not provided. The user would see e.g. "unknown field `y`" when they wrote `new Point { x: 1 }`. | Add a new error variant `MissingField { name }` (or reuse `InitArgCount` with the right context), and use it here instead of `InitUnknownField`. |
| 3 | `type_check.rs` | 1597-1651 | **Missing test coverage for `InitArgType`.** No test verifies that positional init with wrong arg types produces `InitArgType`. Example: `new Point(1, true)` when y expects `Int`. Similarly, no test for type mismatch in named mode (`Ref` path producing wrong type) or `Inline` path type mismatch. | Add tests for each case. Testable example: `composite Point { x: Int y: Int }; let p = new Point(1, true)` should produce `InitArgType` for arg 1. |
| 4 | `mir.rs` | 228-251 | **Binding CFGs stored as `ItemResult::Proc`.** `HirItem::Binding` is lowered to `ItemResult::Proc(name, cfg)`, conflating bindings with procedures in the MIR `procs` map. A binding and a proc with the same interned name would silently overwrite each other (HashMap collision). | Add `ItemResult::Binding(Spur, Cfg)` variant and handle it in `lower()`. Or use a separate `bindings` map in `MirProgram`. |
| 5 | `type_check.rs` | 1082-1100 | **Positional args with `fields = None` silently accepts any count.** If `find_composite_fields` returns `None` (composite def not found in any module), the positional count check and type checks are skipped entirely — args of any length are accepted without error. While this path requires a name-resolution bypass, it's a defensive gap. | When `fields` is `None`, still emit an error (the composite should always be findable post-resolution; if not, something is wrong). |

### ✅ PASS

- **Correctness of named→positional reordering**: Correct. The Named handler iterates over `expected_fields` in declaration order and looks up each in `field_map`, producing args in the correct composite field order.

- **Arg count validation (positional)**: Correct. Count mismatch produces `InitArgCount` with the composite name, expected count, and actual count.

- **Arg type validation (positional)**: Correct. Each arg is type-checked against `expected_fields[i].ty` and `InitArgType` is emitted on mismatch.

- **`FieldValue::Ref` resolution**: Correct. Uses `self.resolutions.get(&ident.id)` → resolves to `Binding(def_id)`/`Param(def_id)`/`CompositeField(def_id)` → looks up type in `decl_types`. Type mismatch produces `InitArgType`.

- **`FieldValue::Inline` recursion**: Correct. Recursively calls `check_init_expr` for nested `new` expressions, sharing the same `decl_types` map.

- **HIR output**: `HirItem::Binding` and `HirExprKind::MakeComposite` are correctly structured and match the MIR lowering expectations.

- **MIR `Op::MakeComposite` lowering**: Correct. Args are lowered first, then `MakeComposite` is emitted with the type and positional arg values. `MirVerify` correctly checks arg temps are defined and don't have `Unknown` type.

- **Existing patterns followed**: `check_init_expr` follows the same error-reporting pattern as `infer_expr`, uses `resolve_type_to_ty` consistently, and pushes to `self.errors`.

- **Error types**: 3 new `TypeErrorKind` variants (`InitArgCount`, `InitArgType`, `InitUnknownField`) are well-structured with proper Display messages.

- **collect_declared_types**: Correctly handles `BindingKind::Init` to pre-declare the binding's type for forward references.

- **All 160 tests pass** (0 failed, 7 pre-existing ignores).

**Verdict: PASS** — No CRITICAL or HIGH findings. The 5 MEDIUM issues (2 validation gaps, 1 misleading error message, 1 test gap, 1 design smell) should be addressed in follow-up work.
</conversation_update>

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
Audit naming conventions in the rail compiler at /home/pontes/rail per the Rust API Guidelines.

Check these specific items across ALL source files in `rail-core/src/` and `railc/src/`:

### C-CASE — Casing per RFC 430
- Types/traits: UpperCamelCase? (`StructName`, `TraitName`)
- Functions/methods/vars: snake_case? (`fn do_thing()`)
- Constants/statics: SCREAMING_SNAKE_CASE?
- Find any violations

### C-CONV — Conversion prefixes
- `as_` for free/borrowed→borrowed conversions
- `to_` for expensive conversions (allocating)
- `into_` for owned→owned conversions
- Check any conversion methods

### C-GETTER — Getter naming
- Getters should NOT use `get_` prefix (use `name()` not `get_name()`)
- `get` is only acceptable when there's a single obvious thing to get
- Find violations

### C-ITER — Collection iteration
- Collections should provide `iter()`, `iter_mut()`, `into_iter()`
- Check if any collections are missing these

### C-WORD-ORDER — Error type naming
- Error types should use verb-object order: `ParseAddrError` not `AddrParseError`
- Check error type names

For each finding, return: file, line, guideline code, current name, suggested fix.

---

ASSISTANT:
Let me get the full symbol map and source files to perform the audit systematically.

---

ASSISTANT:
Let me read the key source files to inspect naming patterns.

---

ASSISTANT:
Now I have enough data. Let me do targeted checks for remaining areas.

---

ASSISTANT:
## Naming Convention Audit: rail compiler

### CodeGraph Status
- installed: yes | indexed: yes | used: yes
- Tools used: `cartog_stats`, `cartog_search` (×4), `cartog_context`, `cartog_rag_search`, `grep` (×7), `read` (×14)

### Files Explored
`rail-core/src/lib.rs`, `ast.rs`, `unit.rs`, `lexer.rs`, `interner.rs`, `pretty.rs`, `parser/mod.rs`, `semantic/mod.rs`, `semantic/hir.rs`, `semantic/session.rs`, `semantic/resolution.rs`, `semantic/type_check.rs`, `optimizer/mod.rs`, `optimizer/mir.rs`, `optimizer/passes/mod.rs`, `optimizer/passes/fold.rs`, `optimizer/passes/dce.rs`, `optimizer/passes/cfg.rs`, `optimizer/passes/ip.rs`, `railc/src/lib.rs`

---

### C-CASE — Casing per RFC 430

**Verdict: COMPLIANT — no violations found**

| Check | Result |
|---|---|
| Types/traits (UpperCamelCase) | All public types ✅ — `ProcDef`, `ExprKind`, `TypeChecker`, `MirLower`, `ResolutionError`, `HirProgram`, etc. |
| Functions/methods (snake_case) | All ✅ — `resolve_program()`, `check_program()`, `infer_expr()`, `alloc_temp()`, `lower_to_mir()`, etc. |
| Variables/fields (snake_case) | All ✅ — `entry_block`, `next_temp`, `type_ribs`, `indent_size`, etc. |
| Enums + variants (UpperCamelCase) | All ✅ — `ExprKind::Lit`, `Terminator::Return`, `BinaryOp::Add`, `ResolutionErrorKind::UnresolvedName` |
| Statics/constants (SCREAMING_SNAKE_CASE) | All ✅ — `INTERNER` (interner.rs:4), `MAX_ITERATIONS` (passes/mod.rs:158) |

---

### C-CONV — Conversion prefixes

**Verdict: 2 VIOLATIONS found**

| File | Line | Guideline | Current Name | Suggested Fix | Rationale |
|---|---|---|---|---|---|
| `rail-core/src/ast.rs` | 262 | `as_` → borrowed→borrowed (cheap) | `PathIdent::as_file_path(&self) -> PathBuf` | `to_file_path()` | Returns a new `PathBuf` (owned, allocating). The `as_` prefix is for zero-cost borrowed→borrowed conversions (e.g., `as_str()`). |
| `rail-core/src/ast.rs` | 347 | `as_` → borrowed→borrowed (cheap) | `ImportDecl::as_file_path(&self) -> PathBuf` | `to_file_path()` | Same issue — delegates to `PathIdent::as_file_path()` which allocates. |

**Why this matters**: The implementation iterates over segments and calls `PathBuf::push()` — clearly allocating. Per the API guidelines, `as_` reserves the right to return something that still borrows from the input (zero-cost). `to_` signals "I might allocate." Callers like `import.as_file_path()` in `resolution.rs:247` would change to `import.to_file_path()`.

No `to_` or `into_` conversion methods found to audit.

---

### C-GETTER — Getter naming

**Verdict: 2 VIOLATIONS found (private methods)**

| File | Line | Guideline | Current Name | Suggested Fix | Rationale |
|---|---|---|---|---|---|
| `rail-core/src/optimizer/mir.rs` | 606 | No `get_` prefix on getters | `MirVerify::get_type(val: &Value) -> Option<Ty>` | `type_of()` or `value_type()` | Returns the type of a MIR value. Despite being private, still violates convention. |
| `rail-core/src/optimizer/mir.rs` | 620 | No `get_` prefix on getters | `MirVerify::get_type_of_op(op: &Op) -> Option<Ty>` | `op_result_type()` or `op_type()` | Returns the result type of an operation. Same issue. |

**Note**: All public data fields use direct field access (`pub field: Type`) with no getter methods, which is idiomatic Rust. These two `get_` methods are the only violations in the entire codebase and are both private. The `MirVerify` struct itself has no public getters at all — its `ret_ty` field is private and unused outside the struct.

---

### C-ITER — Collection iteration

**Verdict: COMPLIANT — no custom collection types exist**

The codebase has no custom collection types that wrap `Vec`/`HashMap`/`SlotMap` with additional iteration logic. All iterable types are directly from `std` (HashMap, HashSet, Vec, VecDeque) or `slotmap` (SlotMap), which already provide `iter()`, `iter_mut()`, `into_iter()` as appropriate.

Notable owned data containers:
- `Cfg::blocks: SlotMap<BlockId, BasicBlock>` — from `slotmap` crate, standard iteration ✅
- `MirProgram::procs: HashMap<Spur, Cfg>` — standard ✅
- `Resolver`'s `type_ribs/value_ribs/state_ribs: Vec<Rib>` — private `Vec`, `Rib` is private ✅

---

### C-WORD-ORDER — Error type naming

**Verdict: COMPLIANT — no violations found**

All error types follow verb-object order:

| Error Type | File | Line | Pattern |
|---|---|---|---|
| `ResolutionError` | `resolution.rs` | 80 | `ResolveError`-ish (noun + Error) |
| `ResolutionErrorKind` | `resolution.rs` | 85 | same |
| `TypeError` | `type_check.rs` | 157 | `TypeError` ✅ (noun+Error, conventional) |
| `TypeErrorKind` | `type_check.rs` | 264 | same |
| `CompileError` | `session.rs` | 43 | `CompileError` ✅ (verb-object: "compilation error") |
| `LowerError` | `mir.rs` | 119 | `LowerError` ✅ (verb-object: "lowering error") |
| `OptimizeError` | `passes/mod.rs` | 131 | `OptimizeError` ✅ (verb-object: "optimization error") |

---

### Summary

| Guideline | Verdict | Violations |
|---|---|---|
| C-CASE (casing) | ✅ PASS | 0 |
| C-CONV (conversion prefixes) | ❌ FAIL | 2 — `as_file_path` should be `to_file_path` on both `PathIdent` and `ImportDecl` |
| C-GETTER (getter naming) | ❌ FAIL | 2 — `get_type` → `type_of`, `get_type_of_op` → `op_result_type` |
| C-ITER (collection iteration) | ✅ PASS | 0 |
| C-WORD-ORDER (error naming) | ✅ PASS | 0 |

**Total: 4 violations across 2 guidelines, all in `rail-core` (no violations in `railc/` which is essentially a stub).**
</conversation_update>

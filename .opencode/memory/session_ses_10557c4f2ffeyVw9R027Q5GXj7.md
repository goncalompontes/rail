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
Audit the semantic module of the rail compiler at /home/pontes/rail for architecture and code quality.

Thoroughness: very thorough

## Modules to audit

### 1. rail-core/src/semantic/resolution.rs
- Two-phase name resolution with rib stacks
- Per-namespace ribs (type, value, state)
- Module loading with circular import detection

**Audit for:**
- Rib stack as `Vec<HashMap<Spur, ResolvedDef>>` — any better structure?
- HashMap for scope lookup vs IndexMap (deterministic ordering)?
- Recursive module loading: `load_module_recursive` — stack depth concerns?
- ResolutionError: struct+enum pattern vs thiserror?
- Output: `HashMap<NodeId, ResolvedDef>` — should NodeId be a newtype?
- `Buffer` param flagged by clippy as `only_used_in_recursion`
- `borrow_deref_ref` pattern at line 570
- Any missing test coverage for edge cases?

### 2. rail-core/src/semantic/type_check.rs
- TypeChecker with interned Ty<'tcx> types
- TypeInterner with hash-consing
- Error collection pattern

**Audit for:**
- TypeInterner hash collision (HashMap<u64, Ty> — bucket-based fix needed?)
- TyKind lifetimes — is 'tcx correct? Arena leaks in tests?
- Error collection: `Vec<TypeError>` — should errors be returned or collected?
- `collapsible_if` patterns at lines 128, 1063, 1091, 1108
- check_expr dead code with #[allow(dead_code)]
- Session::compile returns first error only — multi-error support?
- Type errors use dummy spans — real span threading?
- 1800+ lines — should it be split?

### 3. rail-core/src/semantic/hir.rs
- HIR tree with Box pointers, types embedded directly

**Audit for:**
- Missing Debug on HirProgram, HirItem
- Box vs Vec<Box> vs arena — right choices?
- HirItem only has ProcDef + Startup + Binding, missing Composite?
- Ty from type_check — cross-module dependency acceptable?

### 4. rail-core/src/semantic/session.rs
- Compilation pipeline orchestrator

**Audit for:**
- Session as unit struct — stateless design correct?
- Error propagation: CompileError enum vs anyhow?
- Pipeline: hardcoded steps vs plugin/query system?
- No `new_without_default` clippy warning

For each finding, return:
- Severity: HIGH / MEDIUM / LOW / INFO
- Category: data-structures / type-safety / invariants / best-practices / compiler-patterns / dead-code
- Description
- Recommendation
- Effort: small / medium / large

---

ASSISTANT:
I'll read all four files in parallel to begin the audit.

---

ASSISTANT:
Let me read the remainder of type_check.rs and also check for related files.

---

ASSISTANT:
Let me check the mod.rs and see what clippy is currently reporting.

---

ASSISTANT:
Let me run clippy specifically on the semantic module and also check test coverage.

---

ASSISTANT:
Let me check the NodeId type, and look at how errors are reported in the session.

---

ASSISTANT:
Now I have all the data needed for a complete audit. Let me compile the findings.
</conversation_update>

</existing_memory>

<conversation_update>
ASSISTANT:
Here is the full audit of the semantic module.

---

# Semantic Module Audit: `rail-core/src/semantic/`

## 1. `resolution.rs` (850 lines)

### 1.1 Rib using `HashMap<Spur, ResolvedDef>` — non-deterministic ordering
- **Severity:** LOW | **Category:** best-practices
- **Description:** `Rib` stores bindings in a `HashMap`. Iteration order is randomized per process start (hashbrown's DOS protection). This is fine for lookup correctness, but it means that error messages mentioning "which names are in scope" cannot produce deterministic output, and tests that iterate `resolutions` may be order-dependent unless they use `assert!` with `contains`. The current tests use `.len()` and `matches!` which are order-independent, so this is not yet a bug.
- **Recommendation:** Switch to `IndexMap<Spur, ResolvedDef>` (from `indexmap` crate) if deterministic iteration order matters for diagnostics or test stability. The `indexmap` crate is likely already a transitive dependency through chumsky. Otherwise, no action needed.
- **Effort:** small

### 1.2 `ResolutionError` struct+enum vs `thiserror`
- **Severity:** INFO | **Category:** best-practices
- **Description:** `ResolutionError` wraps `ResolutionErrorKind` in a manual struct, with a manual `Display` impl. The struct-vs-enum split provides no benefit — it's always `ResolutionError { kind: ... }` at construction sites. The manual `Display` impl is correct but verbose (13 lines). The crate does not use `thiserror` anywhere, so this is consistent within the codebase, but `thiserror` would reduce boilerplate and make the error types more uniform with standard practice.
- **Recommendation:** Collapse `ResolutionError` into `ResolutionErrorKind` and derive `thiserror::Error` + `Display`. Or if the project avoids thiserror, keep as-is.
- **Effort:** small

### 1.3 `HashMap<NodeId, ResolvedDef>` — NodeId is already a newtype
- **Severity:** INFO | **Category:** type-safety
- **Description:** `NodeId(pub u32)` at `parser/mod.rs:58` is already a proper newtype wrapper. Clippy does not flag it. The output map is correctly typed. No issue here.
- **Recommendation:** None.
- **Effort:** N/A

### 1.4 `buffer: &mut String` — clippy `only_used_in_recursion`
- **Severity:** LOW | **Category:** dead-code
- **Description:** The `buffer` parameter on `load_module_recursive` (line 230) is flagged by clippy because it is passed unchanged through the recursive call (line 269) but **never written to**. The comment says "reused across parses to avoid repeated allocations," but `parse_file` (line 700) creates its own `String` internally. The `buffer` is dead weight.
- **Recommendation:** Remove the `buffer` parameter and its `&mut String` initialization in `load_modules`. The `parse_file` helper already manages its own buffer.
- **Effort:** small

### 1.5 `match &*expr.kind` — clippy `borrow_deref_ref`
- **Severity:** LOW | **Category:** best-practices
- **Description:** Line 570: `match &*expr.kind` should be `match expr.kind` (auto-deref applies). Clippy flags this.
- **Recommendation:** Remove the redundant `&*`.
- **Effort:** trivial

### 1.6 Recursive module loading — stack depth concerns
- **Severity:** MEDIUM | **Category:** invariants
- **Description:** `load_module_recursive` is recursive with no depth limit. A deeply nested import chain (e.g., A imports B imports C ... imports Z) will cause a stack overflow. Rust's default stack is 2MB on Linux; each frame is ~hundreds of bytes, so ~5000 levels could overflow. While unlikely in practice, a malicious or accidentally circular import (when circular detection fails, e.g., through symlinks or different path normalizations) could trigger stack overflow. The circular import detection uses `HashSet<PathBuf>`, which correctly handles the same path, but path normalization differences (`./foo` vs `foo`) could bypass it.
- **Recommendation:** (a) Canonicalize paths with `fs::canonicalize` before inserting into `loading` and `modules`. (b) Add a max-depth counter (e.g., 128) and emit a `CircularImport`-like error if exceeded. (c) Alternatively, convert the recursion to an explicit `Vec<(PathBuf, &Program)>` stack to avoid overflow entirely.
- **Effort:** medium

### 1.7 `Resolver::new()` — clippy `new_without_default`
- **Severity:** LOW | **Category:** best-practices
- **Description:** `Resolver::new()` is a zero-arg constructor that clippy wants paired with `Default`. Since all fields are empty collections, `Default` would be identical.
- **Recommendation:** Add `impl Default for Resolver<'_>` or `#[derive(Default)]` (with manual Default for the lifetime).
- **Effort:** trivial

### 1.8 Module-level binding exports — inconsistent with docs
- **Severity:** LOW | **Category:** invariants
- **Description:** `push_module_ribs` (line 332) inserts binding names into the value rib, and `collect_export_defs` (line 291) exports bindings. But `push_module_ribs` does NOT insert proc and composite names into the value namespace — only types. The doc comment says "every top-level item's name", which is ambiguous. This is correct behavior (procs are type-namespaced, bindings are value-namespaced), but the comment on line 328-330 says "bindings → value rib" without clarifying that procs/composites go to type rib.
- **Recommendation:** Clarify the doc comment.
- **Effort:** trivial

### 1.9 Test coverage gaps — resolution.rs has only 8 tests
- **Severity:** MEDIUM | **Category:** dead-code
- **Description:** The 8 tests cover basic resolution, unresolved names, params, shadowing, and missing imports. Missing coverage for:
  - Actors and state name resolution (`resolve_actor` is untested)
  - Composite field resolution (`resolve_composite`)
  - Transitions with conditions and actions
  - `BindingKind::Init` resolution (positional + named)
  - `FieldValue::Inline` resolution
  - Imports: `Wildcard` vs `Selected`
  - MethodCall resolution
  - Multiple `import` statements
  - Nested blocks with scoping
  - Successful import (requires filesystem mocking)
- **Recommendation:** Add tests for each untested path. At minimum, test actors, composite fields, and Init binding resolution.
- **Effort:** medium

---

## 2. `type_check.rs` (1826 lines)

### 2.1 `TypeInterner` hash collisions — `HashMap<u64, Ty>` is bucket-based
- **Severity:** INFO | **Category:** data-structures
- **Description:** The interner uses `HashMap<u64, Ty<'tcx>>` keyed by `hash_tykind`. The `intern` method (line 124) correctly handles collisions: it gets the bucket by hash, then checks `PartialEq` via `**existing == kind`. There is no linked-list-of-buckets issue here because `HashMap` handles buckets internally. The collision check is correct. However, the hash function uses `DefaultHasher` which is DOS-resistant but not stable across process runs — this means deduplication is per-session only, which is fine for a compiler.

# Phased Refactoring Plan — Rail Compiler Codebase

## Overview

Reduce complexity in 5 hot-spot files across the Rail compiler (total ~7000 lines) through safe, surgical refactoring. No behavior changes, no public API breakage, all tests pass after each step.

## Files Summary

| File | Current Size | Tests | Primary Issues |
|------|-------------|-------|---------------|
| `rail-core/src/semantic/resolution.rs` | 953 | — | 43-line function, 8-level nesting |
| `rail-core/src/optimizer/mir.rs` | 1514 | 26 | 11-level nesting, 41-line test |
| `rail-core/src/semantic/type_check.rs` | 1968 | 48 | 95-line Display impl, 12-level nesting, file size |
| `rail-core/src/optimizer/passes/fold.rs` | 1203 | 34 | 1203 lines, file size |
| `rail-core/src/pretty.rs` | 1360 | 31 | 115-line test, 62-line function |

## Success Criteria

- [ ] `cargo build -p rail-core` succeeds after each file
- [ ] `cargo test -p rail-core` passes after each file (all 139+ tests)
- [ ] `cargo clippy -p rail-core -- -D warnings` passes
- [ ] No public API changes (no function signatures changed that are `pub` and used outside the file)
- [ ] Line count reduction in each target file (or extraction into submodules)

## Dependencies

**No ordering dependencies between files.** Each file can be refactored independently. The phases are ordered by risk/complexity (smallest/least risky first, building momentum).

---

## Phase 1 — `resolution.rs` (name resolution)

**Risk level:** Low. Private helper functions with well-understood scope.

### Step 1.1 — Extract `insert_import_into_ribs` helper
**File:** `rail-core/src/semantic/resolution.rs`
**Task:** Extract the duplicate `match def { ... }` logic appearing in both the `Wildcard` and `Selected` arms of `resolve_import` (lines 470-478 and 484-491) into a private helper:
```rust
fn insert_import_into_ribs(
    type_rib: &mut Rib,
    value_rib: &mut Rib,
    name: Spur,
    def: ResolvedDef,
) { ... }
```
**Effect:** Eliminates duplicated match, reduces nesting in `resolve_import` from 8 to 4 levels, and shortens the function from 43 to ~24 lines.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 1.2 — (Optional) Move `ResolvedDef` enum to `ir.rs`
**File:** `rail-core/src/semantic/resolution.rs` + `rail-core/src/semantic/ir.rs`
**Task:** If `ResolvedDef` is imported by other files beyond `resolution.rs` and `type_check.rs`, consider moving it to `ir.rs` alongside `DefKind` since they are closely related. Check all import sites first.
**Verify:** `cargo build -p rail-core` (type-check only)

### Phase 1 Verification
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

---

## Phase 2 — `optimizer/mir.rs` (MIR types and verification)

**Risk level:** Medium. The verify pass has nested logic but no external API changes.

### Step 2.1 — Extract `verify_binary_op` method
**File:** `rail-core/src/optimizer/mir.rs`
**Task:** Extract the binary op type verification logic (lines 720-749) from `verify_cfg` into a standalone associated function:
```rust
impl Verifier<'_> {
    fn verify_binary_op(
        block_id: BlockId,
        dst: TempId,
        op: &BinaryOp,
        lt: &TyKind<'_>,
        errors: &mut Vec<String>,
    ) { ... }
}
```
**Effect:** Reduces nesting in the main loop from 11 to 6. Makes the match arms testable independently.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 2.2 — Extract `test_verify_rejects_binary_type_mismatch` helper data
**File:** `rail-core/src/optimizer/mir.rs`
**Task:** The 41-line test (line ~1311) constructs verbose MIR setup boilerplate. Extract a `fn make_single_block_cfg(...)` test helper (if one doesn't already exist) or reuse the one in `fold.rs` by moving shared test utilities to a common location.
**Note:** First check if the `single_block_cfg` helper in `fold.rs` tests can be extracted to a shared `optimizer/test_utils.rs` or used via `super::super::`.
**Verify:** `cargo test -p rail-core`

### Step 2.3 — (Optional) Split MIR types into separate file
**File:** Split `rail-core/src/optimizer/mir.rs`
**Task:** Extract type definitions (`TempId`, `Value`, `Op`, `BasicBlock`, `Terminator`, `Cfg`, `MirProgram`) into `rail-core/src/optimizer/mir/types.rs` and keep the verifier + lowering logic in `rail-core/src/optimizer/mir.rs`. This needs careful updating of all `use` paths across the crate.
**Deferred:** Only do if file still >1000 lines after steps 2.1-2.2.

### Phase 2 Verification
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

---

## Phase 3 — `semantic/type_check.rs` (type checker)

**Risk level:** High. This is the most complex file with the most tests (48). Proceed step by step with verification after each.

### Step 3.1 — Extract `TypeError` Display helpers
**File:** `rail-core/src/semantic/type_check.rs`
**Task:** The 95-line `impl Display for TypeError` (line 166-260) has repetitive `write!` patterns. Extract these into methods on `TypeErrorKind`:
- `fn fmt_type_mismatch(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (for `TypeMismatch` variants)
- `fn fmt_call_error(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (for `CallArgCount`, `CallArgType`, `NotCallable`)
- `fn fmt_init_error(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` (for `InitArgCount`, `InitArgType`, `InitUnknownField`)

Group by related error variants rather than one helper per arm.
**Effect:** Reduces `Display::fmt` to a delegating match of ~10 lines. Each extracted function is 10-25 lines.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 3.2 — Flatten `InitArgType` nesting in `check_init_expr`
**File:** `rail-core/src/semantic/type_check.rs`
**Task:** The 12-level nesting around line 1232 occurs in `check_init_expr` (starts at line 1138). Extract the inner InitExpr matching logic into:
```rust
fn check_init_expr_field_args(
    &mut self,
    init: &'bump InitExpr<'bump>,
    composite_ty: &CompositeTy<'_>,
    decl_types: &mut HashMap<NodeId, Ty<'tcx>>,
    errors: &mut Vec<TypeError<'tcx>>,
) -> Vec<HirExpr<'tcx>> { ... }
```
This captures the body of the `InitKind::Args(args)` and `InitKind::Named(fields)` arms. The outer function delegates to this helper.
**Effect:** Reduces max nesting from 12 to ~5.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 3.3 — Extract `check_init_expr` positional/named arg helpers
**File:** `rail-core/src/semantic/type_check.rs`
**Task:** Further split the logic from step 3.2 into two helpers if the arm bodies remain large:
```rust
fn check_init_positional_args(...) -> Vec<HirExpr<'tcx>> { ... }
fn check_init_named_fields(...) -> Vec<HirExpr<'tcx>> { ... }
```
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 3.4 — Split into submodules (if file still >1000 lines)
**File:** `rail-core/src/semantic/type_check.rs` → `rail-core/src/semantic/type_check/`
**Task:** Split into:
- `rail-core/src/semantic/type_check/mod.rs` — re-exports, `TypeChecker` struct, public API
- `rail-core/src/semantic/type_check/types.rs` — `Ty`, `TyKind`, `TypeError`, `TypeErrorKind`, Display impls
- `rail-core/src/semantic/type_check/check.rs` — `infer_expr`, `check_stmt`, `check_proc`, `check_program`
- `rail-core/src/semantic/type_check/init.rs` — `check_init_expr` and related helpers

Update `rail-core/src/semantic/mod.rs` to point to `type_check` as a module directory.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`
**Rollback:** If build fails, remove the directory, restore the single file, and try a simpler split (e.g., just `types.rs`).

### Phase 3 Verification
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

---

## Phase 4 — `optimizer/passes/fold.rs` (constant folding)

**Risk level:** Low. The logic is straightforward pattern matching on constants. Tests are thorough (34 tests).

### Step 4.1 — Extract binary fold helpers
**File:** `rail-core/src/optimizer/passes/fold.rs`
**Task:** The `fold_constants` function (lines 13-220, ~207 lines) has a large match on `Op::Binary` variants. Extract each operator family into its own helper:
- `fold_int_binary(cfg) -> bool` — all Int arithmetic + comparison folding
- `fold_bool_binary(cfg) -> bool` — all Bool logical + comparison folding
- `fold_float_binary(cfg) -> bool` — all Float arithmetic + comparison folding
- `fold_unary(cfg) -> bool` — Neg/Not folding (currently in `fold_constants`)
**Effect:** `fold_constants` becomes a dispatcher of ~20 lines calling each helper. Each helper is 40-60 lines.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 4.2 — Split tests into separate module
**File:** `rail-core/src/optimizer/passes/fold.rs`
**Task:** The `tests` module (lines 314-1203) is ~889 lines — 74% of the file. Split it into `rail-core/src/optimizer/passes/fold/tests.rs` (or keep inline and add `#[cfg(test)]` module re-export from a submodule).

If splitting the main logic as well:
- `rail-core/src/optimizer/passes/fold/mod.rs` — public API + re-exports
- `rail-core/src/optimizer/passes/fold/fold.rs` — `fold_constants` and helpers
- `rail-core/src/optimizer/passes/fold/propagate.rs` — `propagate_constants`, `replace_value_temps`, `replace_in_value`
- `rail-core/src/optimizer/passes/fold/composite.rs` — `fold_make_composite`

Update `rail-core/src/optimizer/passes/mod.rs` to reference the new module.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`
**Rollback:** If too complex, keep tests inline and only split the production code.

### Phase 4 Verification
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

---

## Phase 5 — `rail-core/src/pretty.rs` (pretty printer)

**Risk level:** Low. Mostly test code and straightforward formatting helpers.

### Step 5.1 — Refactor `composite_basic` test
**File:** `rail-core/src/pretty.rs`
**Task:** The 115-line `composite_basic` test (line ~1236) is a single round-trip test with a large input string. Break it into:
- An inline string constant for the input program
- Helper function `assert_roundtrip(source: &str)` that parses and pretty-prints
- Several focused test cases rather than one monolithic test

Example structure:
```rust
fn assert_roundtrip(source: &str) { ... }

#[test]
fn composite_basic() { assert_roundtrip(BASIC_COMPOSITE_SOURCE); }

#[test]
fn composite_with_methods() { assert_roundtrip(OTHER_SOURCE); }
```
**Effect:** Each test is ~5 lines. The source strings can be module-level constants.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 5.2 — Simplify `Expr::fmt_with`
**File:** `rail-core/src/pretty.rs`
**Task:** The 62-line `fmt_with` for `Expr` (line 169-230) has 10 match arms with similar structure (format child, write punctuation). Extract a helper:
```rust
fn fmt_comma_separated<T: DisplayWith<Ctx = PrettyCtx>>(
    items: &[T],
    f: &mut fmt::Formatter<'_>,
    ctx: &mut PrettyCtx,
) -> fmt::Result { ... }
```
Then use it in `Call`, `MethodCall`, and any other comma-separated formatting.
**Effect:** Reduces `fmt_with` from 62 lines to ~45. The helper is ~12 lines.
**Verify:** `cargo build -p rail-core && cargo test -p rail-core`

### Step 5.3 — (Optional) Split pretty.rs by AST node type
**File:** `rail-core/src/pretty.rs`
**Task:** If file remains >800 lines after steps 5.1-5.2, split into:
- `rail-core/src/pretty/mod.rs` — `DisplayWith` trait, `PrettyCtx`, re-exports
- `rail-core/src/pretty/expr.rs` — `Expr::fmt_with`
- `rail-core/src/pretty/stmt.rs` — `Stmt::fmt_with`, `Block::fmt_with`
- `rail-core/src/pretty/item.rs` — `ProgramItem`, `ProcDef`, `CompositeDef`, etc.

### Phase 5 Verification
```bash
cargo build -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

---

## Effort Summary

| Phase | File | Est. Time | Complexity | Risk |
|-------|------|-----------|------------|------|
| 1 | resolution.rs | 30 min | Low | Low |
| 2 | mir.rs | 45 min | Medium | Low |
| 3 | type_check.rs | 2-3 hrs | High | High |
| 4 | fold.rs | 1 hr | Low | Low |
| 5 | pretty.rs | 45 min | Low | Low |
| **Total** | **All 5 files** | **~5-6 hrs** | | |

## Test Plan

After each phase, run:
```bash
cargo build -p rail-core 2>&1
cargo test -p rail-core 2>&1
cargo clippy -p rail-core -- -D warnings 2>&1
```

Current test counts:
- `type_check.rs`: 48 `#[test]` functions
- `fold.rs`: 34 `#[test]` functions
- `pretty.rs`: 31 `#[test]` functions
- `mir.rs`: 26 `#[test]` functions
- `resolution.rs`: tested indirectly via integration tests

All must continue to pass. Any failure means the refactoring introduced a behavioral change and must be reverted.

## Rollback Plan

If any step fails to build or pass tests:
1. **Revert the specific extraction** — `git checkout -- <file>` for that single file
2. **Analyze what went wrong** — was it a moved import, a visibility issue, or a logic change?
3. **Retry with a smaller extraction** — extract fewer lines at once
4. If a file split fails (Phase 3.4, 4.2, 5.3), **abandon the split** and keep code in the original file — the inline extractions alone provide most of the value

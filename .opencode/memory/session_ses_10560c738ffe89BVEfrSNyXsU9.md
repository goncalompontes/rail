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
Create a detailed implementation plan for Phase 7 of the rail compiler at /home/pontes/rail.

## Phase 7: Architecture Audit and Design Improvements

### Decisions to trace (from DISCUSS.md)
D-20: P0 clippy → P1 resolver → P2 MirLower Result → P3 Debug derives → P4 Literal::Unit → P5 configs → P6 docs
D-21: ACs include no test regressions + docs compile

### Current clippy state (19 errors with `-D warnings`)

| Lint | Files | Fix |
|------|-------|-----|
| `too_many_arguments` | ast.rs:405 (ProcDef::new, 8 args) | Add `#[allow(clippy::too_many_arguments)]` or box args |
| `new_without_default` | mir.rs:146 (MirLower), mir.rs:566 (MirVerify), parser/mod.rs:71 (NodeIdGen), pretty.rs:23 (PrettyCtx), resolution.rs:164 (Resolver), session.rs:68 (Session) | Add `impl Default` for each |
| `explicit_auto_deref` | mir.rs:451 | Remove redundant `*` deref |
| `collapsible_if` | mir.rs:627,634,647,699; type_check.rs:128,1063,1091,1108 | Collapse nested ifs |
| `let_and_return` | import.rs:38 | Return directly |
| `only_used_in_recursion` | resolution.rs:230 | Remove unused param or add allow |
| `borrow_deref_ref` | resolution.rs:570 | Replace `&*x` with `x` |

### Implementation steps

**Step 1 — Workspace resolver** (Cargo.toml root)
- Add `resolver = "3"` to workspace `[workspace]` section

**Step 2 — Clippy fixes (parallel-able)**
- Fix all 19 clippy errors across 7 files
- Most are mechanical (add Default, collapse if, remove deref)

**Step 3 — Debug derives** (hir.rs)
- Add `#[derive(Debug)]` to `HirProgram` and `HirItem`

**Step 4 — Literal::Unit** (ast.rs)
- Add `Unit` variant: `pub enum Literal { Int(i64), Float(f64), Bool(bool), String(Spur), Unit }`
- Update all match arms on Literal throughout the codebase
- Handle Unit in Display impls, type checker, MIR lowering
- Replace `Value::Const(Literal::Bool(false))` with `Value::Const(Literal::Unit)` in mir.rs

**Step 5 — MirLower returns Result** (mir.rs)
- Change `lower()`, `lower_item()`, `lower_block()`, `lower_expr()`, `lower_if()` to return `Result<..., String>`
- Replace `expect()` and `panic!()` with `Err(...)`
- Propagate errors to callers

**Step 6 — Config files**
- Create `.rustfmt.toml` with `edition = "2024"`, `max_width = 120`
- Create biome or `clippy.toml` with `too-many-arguments-threshold = 12`

**Step 7 — Docs**
- Create `docs/` directory
- Create `docs/language.md` with Rail language overview

### Wave structure
- Wave 1 (parallel): Steps 1, 3, 4 are independent
- Wave 2 (parallel): Steps 2, 6, 7 are independent (after Wave 1)
- Wave 3 (depends on 1+2): Step 5 (MirLower Result — may need debug derives and clippy fixes first)

Return the full PLAN.md content as text.

---

ASSISTANT:
I need to explore the current state of the codebase to understand the architecture before writing the plan. Let me gather context.

---

ASSISTANT:
Now let me examine the key source files to understand the current state for each change:

---

ASSISTANT:
Now let me read the specific files that need changes:

---

ASSISTANT:
Let me check the MIR lower signatures and `expect` calls:

---

ASSISTANT:
Now I have all the context I need. Let me create the comprehensive plan.

---

ASSISTANT:
Here is the implementation plan for Phase 7:

# Plan: Phase 7 — Architecture Audit and Design Improvements

## Overview
Code quality sweep across the rail compiler — fix all 19 clippy errors blocking `-D warnings`, add workspace resolver, add missing `Debug` derives, introduce `Literal::Unit`, convert `MirLower` panics to `Result`, create config files, and start the `docs/` directory with Rail language documentation.

## Requirements (per D-20, D-21)
- P0: Fix all clippy errors — `cargo clippy -- -D warnings` passes
- P1: Add `resolver = "3"` to workspace `[workspace]` section
- P2: `MirLower` returns `Result` instead of panicking with `expect()`/`panic!()`
- P3: `#[derive(Debug)]` on `HirProgram` and `HirItem`
- P4: Add `Literal::Unit` variant and replace `Value::Const(Literal::Bool(false))` placeholder
- P5: Create `.rustfmt.toml` and `clippy.toml` config files
- P6: Create `docs/` directory with Rail language overview
- `cargo test` passes with no regressions
- `cargo doc --no-deps` passes without errors

## Architecture Changes
- Modified: `rail-core/src/ast.rs` — add `Literal::Unit`, add `#[allow(clippy::too_many_arguments)]` on `ProcDef::new`
- Modified: `rail-core/src/optimizer/mir.rs` — clippy fixes, Literal::Unit, MirLower returns Result
- Modified: `rail-core/src/semantic/hir.rs` — add Debug derives
- Modified: `rail-core/src/semantic/type_check.rs` — collapsible_if fixes, Literal::Unit handling
- Modified: `rail-core/src/pretty.rs` — add Default for PrettyCtx, Literal::Unit Display arm
- Modified: `rail-core/src/parser/mod.rs` — add Default for NodeIdGen
- Modified: `rail-core/src/semantic/resolution.rs` — add Default for Resolver, fix only_used_in_recursion, fix borrow_deref_ref
- Modified: `rail-core/src/semantic/session.rs` — add Default for Session
- Modified: `rail-core/src/parser/import.rs` — fix let_and_return
- Modified: `rail-core/src/semantic/mod.rs` (if re-exporting NodeIdGen changes needed)
- Modified: `Cargo.toml` — add `resolver = "3"` to `[workspace]`
- New: `.rustfmt.toml` — edition 2024, max_width 120
- New: `clippy.toml` — too-many-arguments-threshold = 12
- New: `docs/language.md` — Rail language overview

## Implementation Steps

### Wave 1 (parallel — no dependencies between steps)

#### Step 1 — Workspace resolver
**File**: `Cargo.toml` (root)
**Task**: Add `resolver = "3"` to the `[workspace]` section. This enables the v3 feature resolver (required by Rust 2024 edition for workspace members) and silences the resolver warning.
**Change**: Insert `resolver = "3"` after `members = [...]`:
```toml
[workspace]
resolver = "3"
members = [
    "rail-core",
    "railc",
]
```
**Verify**: `cargo metadata --format-version 1 --no-deps` succeeds without warnings about resolver

#### Step 2 — Debug derives
**File**: `rail-core/src/semantic/hir.rs`
**Task**: Add `#[derive(Debug)]` to `HirProgram` and `HirItem`. The HIR program and items are the primary output of type checking — Debug is needed for logging and diagnostic purposes.
**Changes**:
- Line ~16: `pub struct HirProgram<'tcx>` → `#[derive(Debug)] pub struct HirProgram<'tcx>`
- Line ~21: `pub enum HirItem<'tcx>` → `#[derive(Debug)] pub enum HirItem<'tcx>`
**Verify**: `cargo check -p rail-core` succeeds, and both types are `Debug`-printable

#### Step 3 — Literal::Unit
**File**: `rail-core/src/ast.rs` + all match sites
**Task**: Add `Unit` variant to `Literal` enum and update every match arm across the codebase. Then replace the `Value::Const(Literal::Bool(false))` placeholder for void blocks/if-without-else with `Value::Const(Literal::Unit)`.
**Changes**:
1. `ast.rs` line ~63-69: Add `Unit` variant:
   ```rust
   pub enum Literal {
       Int(i64),
       Float(f64),
       Bool(bool),
       String(Spur),
       Unit,
   }
   ```
2. `pretty.rs` line ~99: Add match arm:
   ```rust
   Literal::Unit => f.write_str("unit"),
   ```
3. `semantic/type_check.rs` line ~651-655: Add match arm:
   ```rust
   Literal::Unit => self.unit_ty,  // or equivalent
   ```
   (May need to ensure `unit_ty` exists or use an existing Unit type)
4. `optimizer/mir.rs`:
   - Line ~380: `None => Value::Const(Literal::Bool(false))` → `None => Value::Const(Literal::Unit)`
   - Line ~532-534: Update comment and change `Literal::Bool(false)` to `Literal::Unit`
   - Update the comment that says "since there's no Literal::Unit variant"
5. Check all other `Literal::` match sites — any exhaustive match on Literal must have the new arm. Non-exhaustive matches (using `..` or `_`) are fine.
**Verify**: `cargo build` succeeds with no "non-exhaustive patterns" errors

### Wave 2 (parallel — independent of each other, after Wave 1)

#### Step 4 — Clippy fixes
**Files**: Multiple (7 files, 19 errors)
**Task**: Fix all 19 clippy errors. Can be parallelized within the step by fixing independent lints simultaneously.

**4a — `too_many_arguments`** (ast.rs:405)
- `ProcDef::new` has 8 parameters which exceeds the default threshold of 7
- Fix: Add `#[allow(clippy::too_many_arguments)]` on the `new` function

**4b — `new_without_default`** (6 structs)
- For each struct that has `pub fn new()` but no `impl Default`:
  - `MirLower` (mir.rs:146): Add `impl Default for MirLower<'tcx> { ... }` or `impl<'tcx> Default for MirLower<'tcx> { fn default() -> Self { Self::new() } }`
  - `MirVerify` (mir.rs:566): Same pattern
  - `NodeIdGen` (parser/mod.rs:71): Add `impl Default for NodeIdGen { ... }`
  - `PrettyCtx` (pretty.rs:23): Add `impl Default for PrettyCtx { ... }`
  - `Resolver` (resolution.rs:164): Add `impl<'bump> Default for Resolver<'bump> { ... }`
  - `Session` (session.rs:68): Add `impl Default for Session { ... }`

**4c — `explicit_auto_deref`** (mir.rs:451)
- `Op::MakeComposite { ty: *ty, args: arg_vals }` — `ty` is already `Ty<'tcx>` (a reference), `*ty` is redundant
- Fix: Change to `Op::MakeComposite { ty, args: arg_vals }`

**4d — `collapsible_if`** (mir.rs:627,634,647,699; type_check.rs:128,1063,1091,1108)
- Collapse nested `if let` into single `if let ... && ...`:
  - mir.rs:627: `if let Some(ty) = cond_ty { if !matches!(*ty, ...) {` → `if let Some(ty) = cond_ty && !matches!(*ty, ...) {`
  - mir.rs:634: Same pattern for `self.ret_ty`
  - mir.rs:647: `if let Value::Temp(_, ty) = arg { if matches!(*ty, ...) {`
  - mir.rs:699: Same pattern
  - type_check.rs:128: `if let Some(existing) = self.types.get(&hash) { if **existing == kind {`

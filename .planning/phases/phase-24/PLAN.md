# UltraWork Plan: MVP Gap Register + Document Organization + Recode Restructure

## Overview

Three deliverables in one coordinated operation: (A) produce a structured gap register of everything missing to complete the MVP, (B) clean up root-level clutter and consolidate documentation, and (C) restructure the recode module from flat files into folder-based modules.

## Requirements

- **A:** Categorized gap register by subsystem (parser, IR, checker, optimizer, codegen, CLI), each gap marked MVP-required, Phase-25+, or Deferred
- **B:** Delete 6 temp/obsolete root files, consolidate docs into `docs/`, archive planning phases 1-14
- **C:** Split flat recode/ into core/, ir/, check/ folder modules with proper mod.rs declarations; delete dead const_fold.rs; all imports updated; full test suite passes

## Architecture Changes

- **New dirs:** `rail-core/src/recode/core/`, `rail-core/src/recode/ir/`, `rail-core/src/recode/check/`
- **Split files:** `id_vec.rs` → `core/id.rs` + `core/id_vec.rs`; `hir.rs` → `ir/program.rs` + `ir/value.rs` + `core/id_map.rs` + `check/builder.rs`
- **Move files:** `ty.rs` → `ir/ty.rs`
- **Delete files:** `recode/const_fold.rs` (dead code, 745 lines)
- **Archive:** `.planning/phases/phase-1` through `phase-14` → `.planning/archive/`
- **Delete root:** `session_ses_*.md`, `semantics_original_*.md`, `STATE.md`, `fix_pretty2.py`

---

## Implementation Steps

### Wave 1 — Document Cleanup (Deliverable B)

#### Step 1.1 — Delete root-level temp/obsolete files
**Files affected:** 6 root-level files
- `session_ses_12a920c7affeo2pwRuS0XVUn2Y_FULL.md` — DELETE
- `session_ses_12a920c7affeo2pwRuS0XVUn2Y_SUMMARY.md` — DELETE
- `semantics_original_exact.md` — DELETE (superseded by docs/)
- `semantics_original_final.md` — DELETE (superseded by docs/)
- `STATE.md` (root-level) — DELETE (duplicate of `.planning/STATE.md`)
- `fix_pretty2.py` — DELETE
**Verify:** `ls` root shows only config/build/doc files remaining

#### Step 1.2 — Consolidate documentation into docs/
**Files affected:** ~10 files
- Merge `docs/grammar.md` content into `docs/RAIL_SYNTAX.md`, delete `docs/grammar.md`
- Move `research/` files to `docs/`:
  - `research/cs-structure-map.md` → `docs/cs-structure-map.md`
  - `research/ex-controller-integration.md` → `docs/ex-controller-integration.md`
  - `research/exrail-quirks.md` → `docs/exrail-quirks.md`
  - `research/exrail-runtime.md` → `docs/exrail-runtime.md`
  - `research/exrail-spec.md` → `docs/exrail-spec.md`
  - `research/exrail-syntax-notes.md` → `docs/exrail-syntax-notes.md`
- Move `proposals/loco-context-design.md` → `docs/loco-context-design.md`
- Move/reconcile `docs/RECODE_NAME_RESOLUTION_GAPS.md` and `docs/hw-allocation-plan.md` into docs/ (keep as-is, they're already in docs/)
**Verify:** `docs/` contains all documentation files; `research/` directory is empty; `proposals/` directory no longer has loco-context-design.md

#### Step 1.3 — Archive old planning phases
**Files affected:** ~61 files across 14 directories
- Create `.planning/archive/` directory
- Move `.planning/phases/phase-1` through `phase-14` into `.planning/archive/`
- Keep phases 15-24 in current location
**Verify:** `ls .planning/phases/` shows only phase-15 through phase-24; `ls .planning/archive/` shows phase-1 through phase-14

---

### Wave 2 — Recode Module Restructure (Deliverable C)

#### Step 2.1 — Create new directory structure and mod.rs files
**New directories:** `rail-core/src/recode/core/`, `rail-core/src/recode/ir/`, `rail-core/src/recode/check/`
**New files:**
- `rail-core/src/recode/core/mod.rs` — with `pub mod id; pub mod id_vec; pub mod id_map;`
- `rail-core/src/recode/ir/mod.rs` — with `pub mod program; pub mod value; pub mod ty;`
- `rail-core/src/recode/check/mod.rs` — with `pub mod resolve; pub mod typechecker; pub mod ctx; pub mod module_tree; pub mod namespace; pub mod rib; pub mod store; pub mod builder;`
**Verify:** `ls -R rail-core/src/recode/core/` shows 3 .rs files; `ls -R rail-core/src/recode/ir/` shows 3 .rs files; `ls -R rail-core/src/recode/check/` shows 8 .rs files

#### Step 2.2 — Split id_vec.rs into core/id.rs + core/id_vec.rs
**Source:** `rail-core/src/recode/id_vec.rs`
**Target 1:** `rail-core/src/recode/core/id.rs`
- Extract `Id<T>` struct and its impls (PartialEq, Eq, Hash, Clone, Copy, Display, Debug)
- Keep `Slot<T>` and `IdVec<T>` in id_vec.rs
**Target 2:** `rail-core/src/recode/core/id_vec.rs`
- Move `Slot<T>` and `IdVec<T>` with all impls here
- Update use of `crate::recode::id_vec::Id` → `super::id::Id` (or whatever the internal path is)
**Verify:** `cargo check -p rail-core` — look for Id/IdVec import errors in dependent files

#### Step 2.3 — Move IdMap from hir.rs to core/id_map.rs
**Source:** `rail-core/src/recode/hir.rs` (lines ~30-93, the `IdMap` struct + impls)
**Target:** `rail-core/src/recode/core/id_map.rs`
- Extract `IdMap<K, V>` struct, `Default`, `new()`, `insert()`, `get()`, etc.
- Update all imports across the codebase
**Verify:** `cargo check -p rail-core` — fix IdMap import references

#### Step 2.4 — Split hir.rs into ir/program.rs + ir/value.rs
**Source:** `rail-core/src/recode/hir.rs`
**Target 1:** `rail-core/src/recode/ir/program.rs`
- `HirProgram`, `HirProc`, `HirTerminator`, `HirBlock`, `HirStmt`, `HirExpr`, `HirExprKind`, `for_children`, `CallGraph`, `HirSnapshot`
**Target 2:** `rail-core/src/recode/ir/value.rs`
- `Value`, `IntrinsicCall`, `InitBody` types
**Verify:** `cargo check -p rail-core` — fix HirProgram, HirProc, Value, IntrinsicCall, etc. import references

#### Step 2.5 — Move ty.rs to ir/ty.rs
**Source:** `rail-core/src/recode/ty.rs`
**Target:** `rail-core/src/recode/ir/ty.rs`
- Straight copy (no content changes), update mod.rs
**Verify:** `cargo check -p rail-core` — fix Ty, DeviceDef, ProcDef, CompDef, BindDef, DeviceMethod, Field, Param, ProcKind, DeviceKind import references

#### Step 2.6 — Move HirBuilder from hir.rs to check/builder.rs
**Source:** `rail-core/src/recode/hir.rs` (the `HirBuilder` struct + impls)
**Target:** `rail-core/src/recode/check/builder.rs`
**Verify:** `cargo check -p rail-core` — fix HirBuilder import references

#### Step 2.7 — Delete dead const_fold.rs and update mod.rs
**Delete:** `rail-core/src/recode/const_fold.rs` (745 lines, commented out in mod.rs)
**Edit:** `rail-core/src/recode/mod.rs` — remove `//pub mod const_fold;` commented line
**Verify:** `cargo check -p rail-core` — no stale references to `crate::recode::const_fold`

#### Step 2.8 — Update recode/mod.rs for new module structure
**File:** `rail-core/src/recode/mod.rs`
- Declare submodules: `pub mod core; pub mod ir; pub mod check;`
- Remove old flat declarations (`hir`, `id_vec`, `ty`, `const_fold` — commented out)
- Keep existing declarations for: `compile`, `ctx?`, `env`, `error`, `exrail`, `hw`, `module_tree`, `namespace`, `optimizer`, `passes`, `resolve`, `rib`, `store`, `typechecker`
- Note: some of these (`resolve`, `typechecker`, `ctx`, `module_tree`, `namespace`, `rib`, `store`) will be re-exported from `check` module
**Verify:** `cargo check -p rail-core` — clean compilation

#### Step 2.9 — Fix all cross-module imports across the codebase
**Scope:** All files that reference types from the moved/split modules
- Use `cargo check -p rail-core` iteratively to find and fix all broken imports
- Common patterns:
  - `crate::recode::id_vec::Id` → `crate::recode::core::id::Id`
  - `crate::recode::hir::HirProgram` → `crate::recode::ir::program::HirProgram`
  - `crate::recode::hir::HirBuilder` → `crate::recode::check::builder::HirBuilder`
  - `crate::recode::ty::Ty` → `crate::recode::ir::ty::Ty`
- Add `pub use` re-exports in parent `mod.rs` files where ergonomic
**Verify:** `cargo check -p rail-core` — zero errors

#### Step 2.10 — Run full test suite
**Command:** `cargo test -p rail-core`
**Verify:** All tests pass (existing behavior preserved)

---

### Wave 3 — MVP Gap Register (Deliverable A)

#### Step 3.1 — Read REPORT.md full content and extract prior gaps
**Action:** Read existing `.planning/ultrawork/REPORT.md` (424 lines) for catalog of 46+ findings
**Input to register:** All critical/high/medium/low findings from workstreams 1-10

#### Step 3.2 — Produce categorized gap register
**Output file:** `.planning/ultrawork/GAP_REGISTER.md`
**Structure:**
- **Parser subsystem** — `if`/`else` not parsed (MVP), float literals (MVP), missing `*`/`/`%` operators (MVP), no error recovery (Phase 25+)
- **IR subsystem** — call graph skips block expressions (MVP), composite methods not lowered (Phase 25+), named field ref silent fallback (MVP)
- **Checker subsystem** — return types unchecked (MVP), only 3 type checker tests (MVP), no actor/state namespace (Deferred), no circular import detection (MVP), wildcard import visibility (MVP), import conflict detection (MVP)
- **Optimizer subsystem** — const_fold BindRef panic on params (MVP), duplicate const_fold dead file (already handled), specialize TODO cleanup (Phase 25+)
- **Codegen subsystem (EXRAIL)** — DCC address lost (MVP), Loco intrinsics ignore device (MVP), `launch`/`fork`/`send` not yet supported (Deferred), field extraction silent defaults (MVP), `UnloweredDevice` never emitted (Phase 25+)
- **CLI subsystem** — CLI hardcoded to old pipeline (MVP), no end-to-end entry point (MVP), diagnostics bridge missing — no `From<CompileError>` impls (MVP), no `Display` impls for error types (MVP), resolution errors are freeform strings (MVP)
- **Infrastructure** — Notes infrastructure dead code (Phase 25+), HW allocation string-based errors (Phase 25+), no integration tests (MVP)
- **Each item:** Name, severity, affected files, description, classification (MVP/Phase-25+/Deferred)
**Verify:** File exists, covers all subsystems, each item has clear classification

---

### Wave 4 — Verification

#### Step 4.1 — Verify document cleanup
- `ls` root: no session_ses_*, semantics_original_*, STATE.md, fix_pretty2.py
- `ls docs/`: all documentation files, grammar.md absorbed into RAIL_SYNTAX.md
- `ls .planning/phases/`: only phase-15 through phase-24
- `ls .planning/archive/`: phase-1 through phase-14

#### Step 4.2 — Verify recode restructure
- `cargo check -p rail-core` — passes with no warnings
- `cargo test -p rail-core` — all tests pass
- `cargo clippy -p rail-core -- -D warnings` — passes (fix any new lint issues)
- Verify file structure matches architect-approved layout

#### Step 4.3 — Verify gap register
- File exists at `.planning/ultrawork/GAP_REGISTER.md`
- All 6 subsystems represented
- Each gap has a clear priority classification
- Total items matches expectations from REPORT.md

---

## Files Touched Summary

| Deliverable | Files | Nature |
|-------------|-------|--------|
| B — Document cleanup | ~6 delete, ~10 move, ~50 archive | File ops only |
| C — Recode restructure | ~20 source files | Code + imports |
| A — Gap register | 1 new file | Report only |

---

## Success Criteria

- [ ] All 6 temp/obsolete root files deleted
- [ ] `docs/` is the single documentation directory; `grammar.md` merged into `RAIL_SYNTAX.md`
- [ ] Planning phases 1-14 archived to `.planning/archive/`
- [ ] `recode/core/`, `recode/ir/`, `recode/check/` directories exist with proper mod.rs
- [ ] `recode/const_fold.rs` deleted; comment removed from mod.rs
- [ ] `cargo check -p rail-core` passes with zero errors
- [ ] `cargo test -p rail-core` passes with zero failures
- [ ] `cargo clippy -p rail-core -- -D warnings` passes
- [ ] GAP_REGISTER.md produced with categorized entries covering all 6 subsystems
- [ ] Each gap marked MVP-required, Phase-25+, or Deferred

---

## Rollback Plan

- **Document cleanup:** Deleted files can be restored from git. Archived files can be moved back.
- **Recode restructure:** Full git state before Wave 2 via `git stash` or branch. All changes are file moves (no behavior changes), so old state is `git checkout` away.
- **Gap register:** Report-only — no code changes to roll back.

---

## Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|------|-----------|--------|------------|
| Import path changes miss some files | Medium | High | `cargo check` catches all — iterate until clean |
| HirBuilder has internal deps on hir.rs types | Medium | Medium | Handled by keeping HirBlock/HirExpr in ir/program.rs — HirBuilder in check/builder.rs imports from ir::* |
| IdMap has no external dependents | Low | Low | Verify with grep before moving |
| Phase file archive moves break referencing docs | Low | Medium | Update any doc references that point to specific phase files |

# Plan: Phase 7 — Architecture Audit and Design Improvements

## Overview

Two-subphase restructuring of Phase 7. First, a systematic **architecture audit** across the entire compiler pipeline reviewing data structures, type safety, invariant enforcement, Rust best practices, and compiler architecture patterns. Second, **implementation of audit findings**, prioritized by severity, plus the previously identified known issues (clippy, resolver warnings, Debug derives, Literal::Unit).

## Requirements

- 7a: Produce a structured audit report (`.planning/phases/phase-7/AUDIT.md`) covering every module in the pipeline
- 7b: Implement all HIGH-severity findings, as many MEDIUM as practical, plus the P0-P5 known issues
- No regressions in existing tests
- `cargo build -p rail-core` passes
- `cargo clippy -- -D warnings` passes
- `cargo test -p rail-core` passes

## Architecture Changes

- **New file**: `.planning/phases/phase-7/AUDIT.md` — structured audit report
- **Modified**: Various source files per audit findings (to be determined during audit)

---

# Phase 7a — Architecture Audit

Systematic review of each module. Research-only — **no code changes**.

## Audit Process

For each module, examine:
1. **Data structure choices** — Are Vec, HashMap, Box, arena, slotmap, etc. the right collection?
2. **Type safety** — Can invalid states be represented? Should newtypes, enums, or state machines encode constraints?
3. **Invariant enforcement** — Are invariants checked at boundaries or assumed? Should types encode them?
4. **Rust best practices** — Ownership, borrowing, error handling (thiserror/anyhow?), trait design
5. **Compiler architecture patterns** — Visitor pattern, query system, arena patterns, interning
6. **Dead or redundant code** — Unused items, over-abstracted code that could be simplified

Findings use a consistent format:

```
### Finding N.M: Title
- **Severity**: HIGH / MEDIUM / LOW / INFO
- **Category**: data-structures | type-safety | invariants | best-practices | compiler-patterns | dead-code
- **Description**: What the issue is
- **Recommendation**: How to fix it
- **Effort**: small | medium | large
```

---

### Step 1 — Audit Frontend Modules (interner.rs, lexer.rs, ast.rs)

**Files**:
- `rail-core/src/interner.rs`
- `rail-core/src/lexer.rs`
- `rail-core/src/ast.rs`

**Research topics**:

#### interner.rs
- Global `LazyLock<ThreadedRodeo>` — is thread-safe interning necessary for a single-threaded compiler? Could `Rodeo` (non-threaded) with `RefCell` or a scoped interner reduce overhead?
- `resolve()` returning `&'static str` — safe leak or design smell? Could a scoped lifetime work?
- Should interner be threaded through the pipeline as explicit state rather than a global?
- `Spur` (untyped handle) — risk of mixing up interned strings from different domains (identifiers vs. string literals)? Should there be newtype wrappers like `IdentSpur`, `StringLitSpur`?

#### lexer.rs
- `Token<'src>` borrowing from source — lifetime ergonomics for the parser combinators. Is the borrowing pattern causing unnecessary lifetime complexity upstream?
- Error token design — `Token::Error(&'src str)` carries the erroneous text. Would a dedicated error type with span + kind be better?
- Span management — `SimpleSpan` from chumsky. Is a custom span type needed for richer diagnostics (end-of-file handling, multi-line spans)?
- Performance — single-pass iterator-based lexer vs. collecting into `Vec<Token>` upfront. Tradeoffs for error recovery?

#### ast.rs
- `Expr<'bump>` — `Copy` derives on a `&'bump`-based type. Is `Copy` correct? It means every value is a reference into the arena, which is fine, but accidental reuse could cause subtle bugs. Should `Expr` enforce uniqueness at the type level?
- `ExprKind` enum variant sizes — large variants (like `If`) coexist with small ones (like `Int`). Should box small variants to reduce enum size? Measure current size.
- `NodeId` — `Cell<u32>` from `NodeIdGen`. Is interior mutability justified here vs. a plain `&mut u32` in `ParseState`? The design decision says yes (avoids threading through combinators), but verify.
- `Ident<'bump, S>` — two lifetime parameters (bump, span). Is the complexity justified? Could span default to `SimpleSpan`?
- `alloc()` method on `ExprKind` — arena allocation pattern. Is there an alternative (thawing, typed arena) worth considering?
- `ProgramItem` enum — union of `Proc`, `Composite`, `Import`. Is the enum reasonable or should there be a trait-based approach?

**Deliverable**: Findings 1.1 through 1.N in AUDIT.md

---

### Step 2 — Audit Parser Directory

**Files**:
- `rail-core/src/parser/mod.rs` (ParseState, NodeIdGen, Extra, BoxedParser)
- `rail-core/src/parser/program.rs`
- `rail-core/src/parser/expr.rs` (pratt_parser, ident_parser)
- `rail-core/src/parser/stmt.rs` (block_parser)
- `rail-core/src/parser/proc.rs`
- `rail-core/src/parser/composite.rs`
- `rail-core/src/parser/binding.rs`
- `rail-core/src/parser/import.rs`
- `rail-core/src/parser/actor.rs`
- `rail-core/src/parser/startup.rs`
- `rail-core/src/parser/types.rs`

**Research topics**:

- **Chumsky combinator pattern** — is chumsky 0.9.x still the right choice for Rail? Evaluation: ergonomics, error recovery quality, compilation speed, maintenance status.
- **ParseState design** — arena + id_gen + error sink. Does ParseState hold too many responsibilities? Should parsing be pure (arena in, AST out) with errors separated?
- **`ParseState::clone()`** — needed by chumsky's recursive parser pattern. How expensive is it? What state is cloned? Could we avoid cloning with `Rc` or alternative patterns?
- **Error recovery** — chumsky's error recovery strategies. Are we using `skip_then_retry_until`, `skip_then_retry_till`, etc.? What happens on parse errors — do we produce partial ASTs for IDE support, or stop?
- **Combinator decomposition** — each file exports one top-level parser (`pratt_parser`, `block_parser`, `proc_def_parser`, etc.). Is this granularity right? Are tests colocated or missing?
- **BoxedParser type alias** — `BoxedParser<'tok, 'src, 'bump, I, O>` is verbose. Could defaults or a macro simplify?
- **pratt_parser** — operator precedence table. Is the design documented? Are there potential precedence bugs?
- **Spans through combinators** — does chumsky propagate spans correctly into the AST? Spot-check a few constructions.
- **Binding and composite parsing** — do they use the same patterns as proc/expr, or are there inconsistencies?
- **Import and actor parsing** — module system parsing. Is it robust? Error messages for missing imports?
- **Types parser** — type annotation parsing. Does it handle generics, tuples, function types correctly?

**Deliverable**: Findings 2.1 through 2.N in AUDIT.md

---

### Step 3 — Audit Semantic Directory

**Files**:
- `rail-core/src/semantic/resolution.rs`
- `rail-core/src/semantic/type_check.rs`
- `rail-core/src/semantic/hir.rs`
- `rail-core/src/semantic/session.rs`
- `rail-core/src/semantic/mod.rs`

**Research topics**:

#### resolution.rs
- **Rib stack design** — `Vec<Rib>` with `HashMap<Spur, ResolvedDef>` inside each Rib. Is the HashMap adequate for scope sizes? Does Rib order matter for shadowing diagnostics?
- **HashMap vs IndexMap** — scope insertion order matters for diagnostics ("first defined here"). Should Rib use `IndexMap` to preserve insertion order? Check current error messages — do they reference definition order?
- **ResolvedDef enum** — 7 variants (Proc, Composite, Binding, Param, CompositeField, State, Builtin). Are all used? Any dead variants? Is `Builtin` extensible (open-ended) or should it be a separate enum?
- **Recursive module loading** — how does `Resolver` handle circular imports? Is there a cycle detection mechanism?
- **ResolutionError** — `thiserror` derive? Are errors structured enough for good diagnostics (span + kind + context)?
- **Resolver state machine** — does Resolver track phases (pre-pass, resolve pass, finalize)? Could a typestate pattern prevent calling methods in wrong order?

#### type_check.rs
- **TypeInterner** — `HashMap<u64, Ty<'tcx>>` for hash-consing. Collision strategy: the hash is `u64` (64-bit from `fxhash`), and equality is checked via `TyKind::eq`. Are collisions detected correctly? What's the collision rate in practice?
- **TyKind arena pattern** — `Ty<'tcx>` is `&'tcx TyKind<'tcx>`, allocated in a `TypedArena`. Is the typed arena the right choice vs. bumpalo or a plain `Vec`?
- **TypeChecker state** — fields like `interner`, `errors: Vec<TypeError>`. Error collection pattern: collected then returned, or streamed? If collected, when are they returned to the user?
- **`infer_expr`** — 320-line method (lines 644-964). Is this too long? Could it be decomposed into smaller type-checking visitors?
- **`resolve_type_to_ty`** — AST type → interned Ty. Is DoubleHandle/CompositeFile handling complete?
- **Ty<'tcx> alias** — `pub type Ty<'tcx> = &'tcx TyKind<'tcx>;`. Is the lifetime relationship correct? Can `Ty<'tcx>` outlive the `TypedArena`?
- **Error recovery in type checking** — when a type error is found, does inference continue (producing partial HIR) or stop? Should it?
- **Hash impl for TyKind** — manual or derived? Does the hash include all variants? Is `TyKind::Never` hashing handled (from Phase 6)?

#### hir.rs
- **Tree-vs-arena decision** — `HirExpr` uses `Box` for recursion (`Box<HirExprKind>`). Why Box over arena allocation? Is this a deliberate choice for independent HIR lifetime?
- **HirProgram, HirItem** — missing `Debug` derives (P3 in old plan). Check which types need them.
- **HirItem enum** — 3 variants (ProcDef, Binding, Startup). Is this the right granularity for the HIR? Should there be Import or Composite items?
- **Ty lifetime** — `HirExpr` has `ty: Ty<'tcx>`. Is the `'tcx` lifetime correctly threaded through the HIR?
- **HirStmt::Block(Box<HirBlock>)** — Box overhead for nested blocks. Could a `Vec` or arena work?
- **HirExprKind** — corresponds to most AST ExprKind variants minus some. Which are missing and why?

#### session.rs
- **Error propagation** — how do errors flow from parsing → resolution → type checking → lowering? Single error list? Channel? Callback?
- **Multi-error support** — does the session collect multiple errors and report them all at once, or stop at first error?
- **Pipeline architecture** — is the pipeline explicit (parse(), resolve(), type_check(), lower()) or implicit (state machine)? Is it easy to add new phases?
- **Session vs Compiler struct** — should there be a `Compiler` that owns the pipeline, or is a free function sufficient?

**Deliverable**: Findings 3.1 through 3.N in AUDIT.md

---

### Step 4 — Audit Optimizer Directory

**Files**:
- `rail-core/src/optimizer/mir.rs` (MIR types, MirLower, MirVerify)
- `rail-core/src/optimizer/passes.rs`
- `rail-core/src/optimizer/mod.rs`

**Research topics**:

#### MIR types and data structures
- **MirLower panics** — panics on internal compiler errors (P2). Should all panics be replaced with `Result` return? What pattern (thiserror, anyhow, custom enum)?
- **TempId allocation** — `Cell<u32>` counter. Same question as NodeId — is interior mutability justified? Could it be a plain `u32` threaded through lowering?
- **SlotMap usage** — `SlotMap<BlockId, BasicBlock>`. Is slotmap the right choice vs. `Vec<BasicBlock>` + indices? Pros: stable IDs, O(1) removal. Cons: iteration overhead, memory layout. Evaluate.
- **Value enum** — `Temp(TempId, Ty)` vs `Const(Literal)`. Variant sizes? Is Ty duplicated too much?
- **Cfg struct** — fields for blocks, params, ret_ty. Does Cfg conflate lowering state with final IR?
- **BasicBlock** — instructions vector + terminator. Is this the right IR for optimizations? Linear IR vs. graph IR tradeoffs.
- **MirProgram** — HashMap<Spur, Cfg> + Option<Cfg> for startup. Is the HashMap the right collection for proc lookup?

#### MirLower
- **Panic audit** — find every `panic!`, `unreachable!`, `unwrap()`, `expect()` in MirLower. Categorize: should-never-happen (keep as invariant) vs. could-be-user-error (convert to Result).
- **lower_expr control flow** — how many branches? 300+ line method. Could it be decomposed?
- **Composite expression lowering** — how are composite instantiations lowered? Is the pattern consistent with proc calls?
- **Stateful lowering** — `self.temps`, `self.locals`, `self.next_id`. Should these be passed explicitly to make lowering pure?

#### MirVerify
- **Current checks** — what does `verify` currently check? (from Phase 6: Branch cond type, Binary/Float/Unary types, Call args, Return type)
- **Verification gap** — what's NOT checked that could go wrong? (e.g., block graph reachability, temp defined before use, no dangling references)
- **Return type of verify** — `Vec<String>`. Should this return structured errors (enum with span, severity) for better diagnostics?

#### Optimizer passes
- **passes.rs** — what passes exist? Structure: visitor pattern vs. loop-over-blocks?
- **Constant folding** — how is it implemented? Does it handle all BinaryOp variants?
- **Dead code elimination** — does it exist? If not, should it?
- **Pass manager** — is there a PassManager or are passes ad-hoc? Should there be one?

**Deliverable**: Findings 4.1 through 4.N in AUDIT.md

---

### Step 5 — Audit Peripheral Modules (pretty.rs, railc/, Cargo.toml)

**Files**:
- `rail-core/src/pretty.rs`
- `rail-core/src/lib.rs`
- `rail-core/src/unit.rs`
- `railc/src/lib.rs`
- `railc/src/main.rs` (if exists)
- `rail-core/Cargo.toml`, `railc/Cargo.toml`, root `Cargo.toml`

**Research topics**:

#### pretty.rs
- **DisplayWith trait** — `pub trait DisplayWith` with `fmt_with(&self, f, &mut PrettyCtx)`. Is this the right abstraction vs. implementing `Display` directly? When is `PrettyCtx` context actually needed?
- **PrettyCtx design** — indent level, next_var name counter. Is this state machine correct? Thread-safety concerns?
- **Formatting patterns** — `nest()` method for indentation. Is the closure-based API ergonomic?
- **Implementations** — which types implement `DisplayWith`? Are there gaps (missing Display for MIR types?)
- **Test coverage** — existing tests cover AST pretty-printing. Is there coverage for error messages, HIR display?

#### lib.rs + unit.rs
- **Module structure** — re-exports, visibility. Are internal items accidentally public? Are public items accidentally hidden?
- **Unit tests** — where are they (colocated vs. tests directory)? Are integration tests in a separate crate needed?
- **Benchmarks** — any performance benchmarks? Should there be?

#### railc/
- **CLI stub** — current state. Does it parse args, compile, output? Is it a thin wrapper or does it have logic?
- **Binary architecture** — single binary vs. multiple? What subcommands will be needed (compile, check, repl, format)?
- **Error reporting to user** — ariadne integration for source-annotated errors? Current state of error display.

#### Cargo.toml files
- **Dependency audit** — for each dependency: is it used? Latest version? Feature flags minimal?
- **Resolver version** — v1 vs v3 (P1). Workspace-level resolver setting.
- **Edition** — 2024 across all crates. Any edition migration issues?
- **Feature flags** — should there be feature flags for optional components (e.g., different backends)?
- **Lint config** — `[lints]` table vs `.cargo/config.toml`. Current clippy configuration.

**Deliverable**: Findings 5.1 through 5.N in AUDIT.md

---

### Step 6 — Compile Audit Report

**File**: `.planning/phases/phase-7/AUDIT.md`

**Task**: Consolidate all findings from Steps 1-5 into a structured report. Report format:

```markdown
# Architecture Audit Report — Phase 7a

## Summary

| Module | HIGH | MEDIUM | LOW | INFO | Total |
|--------|------|--------|-----|------|-------|
| interner.rs | 0 | 1 | 2 | 0 | 3 |
| ... | | | | | |
| **Total** | **N** | **N** | **N** | **N** | **N** |

## Severity Legend
- **HIGH** — Bugs or correctness issues that could produce wrong output or crash
- **MEDIUM** — Design issues that increase maintenance cost or reduce code quality
- **LOW** — Style, naming, or minor convenience issues
- **INFO** — Observations, documentation gaps, or deferred improvements

--- Individual findings by module ---

## 1. Frontend Modules

### 1.1: Title
- **Severity**: HIGH | MEDIUM | LOW | INFO
- **Category**: ...
- **Description**: ...
- **Recommendation**: ...
- **Effort**: small | medium | large
```

**Priority for Phase 7b implementation**:

1. HIGH findings (implement all)
2. MEDIUM findings (implement as many as time allows)
3. P0-P5 known issues from old plan:
   - P0: Fix clippy errors
   - P1: Workspace resolver v1→v3
   - P2: MirLower panics → Result
   - P3: Missing Debug derives
   - P4: Add Literal::Unit
   - P5: .rustfmt.toml + clippy.toml
4. LOW/INFO findings (implement selected ones)

**Verify**: Report is self-consistent (all HIGH items have corresponding entries, no orphan findings).

---

# Phase 7b — Improvements

Implementation of audit findings and known issues, ordered by priority.

---

### Step 7 — Implement HIGH and MEDIUM Findings

**Files**: Per audit report

**Task**: For each HIGH and MEDIUM finding from AUDIT.md:
1. Create a focused change (one finding per commit where possible)
2. Write or update tests that demonstrate the fix
3. Run `cargo build -p rail-core` and `cargo test -p rail-core`

**Priority order**:
- HIGH findings first (these are potential bugs or correctness issues)
- MEDIUM findings second (design quality improvements)

**Verification per finding**:
- `cargo build -p rail-core` passes
- Tests pass for the affected module
- `cargo clippy -- -D warnings` passes (no new warnings)

---

### Step 8 — Fix Known Issues (P0-P5)

#### 8a — P0: Fix clippy errors
**Files**: Various (all files with clippy errors)

**Task**: Fix all clippy errors across the workspace. Run `cargo clippy -- -D warnings` iteratively until it passes. Common categories:
- Unused variables/imports
- Needless borrows
- Manual range patterns that can be simplified
- Large enum variants (boxing suggestions)
- Wrong self convention
- Derive improvements (Eq on PartialEq types, Copy on Copyable types)

**Verify**: `cargo clippy -- -D warnings` exits with 0

#### 8b — P1: Workspace resolver v3
**Files**: `root Cargo.toml`

**Task**: Add `resolver = "3"` to `[workspace]` in root Cargo.toml for Rust edition 2024 compatibility.

**Verify**: `cargo build` works, no resolver warning

#### 8c — P2: MirLower panics → Result return
**Files**: `rail-core/src/optimizer/mir.rs`

**Task**: Audit panics in MirLower (lower_expr, lower_block, lower_if, lower_item). Convert to `Result<_, MirLowerError>` where the error is recoverable. Keep panics only where the invariant violation is a compiler bug (not user input).

Potential approach: define a `MirLowerError` enum with `thiserror`:
```rust
#[derive(Debug, Error)]
pub enum MirLowerError {
    #[error("unresolved name: {0:?}")]
    UnresolvedName(Spur),
    #[error("type mismatch in call: expected {expected:?}, got {actual:?}")]
    CallTypeMismatch { expected: TyKind, actual: TyKind },
}
```

**Verify**: `cargo test -p rail-core` passes. All internal compiler panics (not user-facing) still use `panic!`/`unreachable!`.

#### 8d — P3: Missing Debug derives
**Files**: `rail-core/src/semantic/hir.rs` and possibly others

**Task**: Add `#[derive(Debug)]` to `HirProgram`, `HirItem`, `HirExpr`, `HirExprKind`, `HirBlock`, `HirStmt`, and any other HIR types missing them. Verify with `cargo build` that all Debug requirements are satisfied.

**Verify**: `cargo build -p rail-core` passes. No `use of undeclared type \`Debug\`` errors.

#### 8e — P4: Add Literal::Unit
**Files**: `rail-core/src/ast.rs`

**Task**: Add `Unit` variant to `Literal` enum (or wherever literals are defined). Replace `Bool(false)` placeholder for unit expressions with `Literal::Unit`. Update all match arms that reference the placeholder.

Affected locations:
- `Literal` enum definition in ast.rs
- Pretty-printing display for `Literal` — add `"Unit"` or `"()"` representation
- HIR expression lowering for unit
- MIR constant folding for unit
- All tests that assert on the old `Bool(false)` placeholder

**Verify**: `cargo test` passes. No references to `Literal::Bool(false)` as unit placeholder remain.

#### 8f — P5: Rustfmt + Clippy configs
**Files**: `.rustfmt.toml`, `clippy.toml` (or in Cargo.toml `[lints]`)

**Task**: Create `.rustfmt.toml` with basic settings matching project conventions (tab vs spaces, line width, etc.). Create clippy configuration (either as file or in Cargo.toml `[lints.clippy]`) that:
- Allows project-specific lint overrides
- Does NOT disable `-D warnings` — that stays in CI

**Verify**: `cargo fmt --check` passes. `cargo clippy -- -D warnings` still passes.

---

### Step 9 — Tests and Verification

**Files**: Various test files

**Task**: Comprehensive verification that all changes work correctly together:

1. **Build verification**:
   - `cargo build -p rail-core` — clean build
   - `cargo build -p railc` — CLI builds
   - `cargo build --workspace` — full workspace

2. **Lint verification**:
   - `cargo clippy -- -D warnings` — zero warnings
   - `cargo fmt --check` — formatting consistent

3. **Test verification**:
   - `cargo test -p rail-core` — all unit and integration tests pass
   - No regressions from Phase 6 tests
   - New tests for any behavioral changes (return types, error handling)

4. **Doc verification**:
   - `cargo doc --no-deps` — documentation builds without errors

5. **Edge cases**:
   - Empty program compiles
   - Programs with only imports resolve
   - Programs with type errors produce diagnostics (not panics)
   - Programs with deeply nested expressions lower to MIR correctly

**Verify**: All of the above exit with 0.

---

## Test Plan

| Step | Test Type | Detail |
|------|-----------|--------|
| Step 1-5 | Research | No tests — manual reading and note-taking |
| Step 6 | Review | AUDIT.md reviewed for consistency |
| Step 7 | Per-finding | Unit tests for each HIGH/MEDIUM fix |
| Step 8a | Integration | `cargo clippy -- -D warnings` |
| Step 8b | Build | `cargo build` resolver warning gone |
| Step 8c | Unit + Integration | MirLower error paths tested, existing lowering tests pass |
| Step 8d | Build | `cargo build -p rail-core` Debug error-free |
| Step 8e | Unit | Literal::Unit display tests, no Bool(false) placeholder |
| Step 8f | Static analysis | `cargo fmt --check`, `cargo clippy` |
| Step 9 | Full suite | `cargo test -p rail-core` exits 0 |

## Wave Structure

```
Wave 1 (parallel — research only):
  Step 1 — Audit frontend modules
  Step 2 — Audit parser directory
  Step 3 — Audit semantic directory
  Step 4 — Audit optimizer directory
  Step 5 — Audit peripheral modules

Wave 2 (sequential, after all of Wave 1):
  Step 6 — Compile audit report into AUDIT.md

Wave 3 (sequential, after Wave 2 — user reviews AUDIT.md):
  Step 7 — Implement HIGH and MEDIUM findings from audit

Wave 4 (parallel, after Wave 2 — independent of Step 7):
  Step 8a — Fix clippy errors
  Step 8b — Workspace resolver v3
  Step 8c — MirLower panics → Result
  Step 8d — Missing Debug derives
  Step 8e — Add Literal::Unit
  Step 8f — Rustfmt + Clippy configs

Wave 5 (sequential, after Waves 3 and 4):
  Step 9 — Tests and verification
```

## Success Criteria

- [ ] AUDIT.md published with findings for all 5 module groups
- [ ] All HIGH findings implemented with tests
- [ ] MEDIUM findings implemented as time allows
- [ ] `cargo clippy -- -D warnings` passes with 0 warnings
- [ ] `cargo fmt --check` passes
- [ ] Workspace resolver set to v3, no warnings
- [ ] MirLower returns Result instead of panicking on recoverable errors
- [ ] Debug derives on HirProgram, HirItem, and all HIR types
- [ ] `Literal::Unit` added, no `Bool(false)` placeholder remains
- [ ] `.rustfmt.toml` and clippy configuration created
- [ ] `cargo test -p rail-core` exits with 0 failures
- [ ] `cargo doc --no-deps` exits with 0 errors

## Rollback Plan

- Audit report (Step 6) is documentation-only — no rollback needed
- Individual commits per finding/issue make selective revert easy
- If MirLower Result change breaks downstream codegen: revert that single commit, keep the rest
- If `Literal::Unit` breaks display output: revert the Literal changes
- Clippy/config changes are purely additive — harmless if wrong

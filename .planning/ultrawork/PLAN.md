# Plan: Phase 2 — Recode Pipeline Deep-Dive Verification & Report

**Pipeline:** UltraWork — Full Review of Recode Pipeline
**Phase:** 2
**Date:** 2026-07-11
**Status:** drafted
**Prerequisites:** Phase 0 (Research) complete — see `RESEARCH.md`
**Workflow:** explore (verify → report → handoff)
**Next phase:** Phase 3 — User discussion → Phase 4 — Fix execution

---

## Overview

Phase 2 converts the high-level findings from Phase 0 research into a rigorously verified, severity-rated audit report. Each of the 10 audit areas from the task is broken into concrete verification steps with specific files to examine, methods to verify, and pass/fail criteria. The output is a single deliverable: `REPORT.md`.

After Phase 2 delivers the report, control returns to the user for discussion and planning fixes (Phase 3+).

---

## Agents

| Agent | Role |
|-------|------|
| `@code-explorer` | Map module dependencies, understand data flow between components |
| `@debug-specialist` | Verify suspected bugs (specialize incompleteness, resolver gaps) |
| `@reviewer` | Code quality review — dead code, debug-only guards, warning potential |
| `@researcher` | Compare old vs new implementations (semantic/ vs recode/) |
| `@tester` | Verify test coverage, design missing test cases |

---

## Phase Structure

```
Phase A: Deep-Dive Verification (10 parallel workstreams)
  │
  │  Workstreams 1-10 each produce their own findings section
  │  Each workstream estimates confidence in each finding
  │
  ▼
Phase B: Report Assembly
  │
  │  Compile all verified findings into REPORT.md
  │  Add severity ratings, summary table, recommendations
  │
  ▼
Phase C: Deliver to User
     │
     User reviews, discusses approaches, confirms bugs
     Then Phase 3+ begin fixing
```

---

# Phase A: Deep-Dive Verification

## Workstream 1 — Parser Completeness & Error Recovery

**Agent:** `@debug-specialist` + `@code-explorer`
**Files:** `rail-core/src/parser/*.rs` (14 files), `rail-core/src/lexer.rs`
**Estimated effort:** ~90 min

### Step 1.1 — Audit error recovery per parser file

For each of the 14 parser files, examine:
- Does the parser use chumsky's `.recover()` combinator?
- If yes, what recovery strategy? (`skip_then_retry_until`, `skip_until`, `via_parser`, etc.)
- Does the recovery produce useful error messages, or just skip?
- Are there parsers with NO recovery at all (panic-on-error behavior)?

**Files to examine:**
- `parser/actor.rs`, `parser/automation.rs`, `parser/binding.rs`, `parser/composite.rs`
- `parser/expr.rs`, `parser/import.rs`, `parser/proc.rs`, `parser/program.rs`
- `parser/route.rs`, `parser/startup.rs`, `parser/stmt.rs`, `parser/types.rs`
- `parser/util.rs`, `parser/mod.rs`

**Verification method:**
- Read each file in prototype mode to find `recover(` calls
- For files with recovery, note the strategy
- For files without recovery, flag as MEDIUM or LOW depending on whether the parser is top-level (bad) or nested-under-recovery (acceptable)
- Check `lexer.rs` for `Token::Error` handling and `lex_with_errors()`

**Verify:**
- [ ] Count of parsers WITH recovery vs WITHOUT
- [ ] Does error recovery chain propagate to top-level program parser?
- [ ] Are recovery strategies consistent, or a mix of approaches?

### Step 1.2 — Check for missing syntax coverage

Compare the parser's AST output types against recode pipeline expectations:
- Does the parser produce all AST node types that HirBuilder expects?
- Are there parser TODOs, panics, or `unreachable!()` branches for valid Rail syntax?

**Verify:**
- [ ] Cross-reference AST node types (ast.rs) against parser output
- [ ] Search for `todo!()`, `unreachable!()`, `panic!()` in parser files
- [ ] Check if parser can parse all constructs used in existing test files

### Step 1.3 — Lexer robustness

- Check `lex_with_errors()` behavior for truly malformed input
- Does it return partial results or abort?
- Are there recoverable tokenization errors?

**Verify:**
- [ ] Lexer error handling strategy documented
- [ ] No panics from the lexer on invalid input

---

## Workstream 2 — Name Resolution Completeness

**Agent:** `@researcher` + `@debug-specialist`
**Files:** `recode/resolve.rs`, `recode/rib.rs`, `recode/namespace.rs`, `recode/store.rs`, `semantic/resolution.rs` (old)
**Estimated effort:** ~90 min

### Step 2.1 — Compare recode/resolve.rs against semantic/resolution.rs

The Phase 0 finding says `resolve.rs` has only a `Resolve` struct definition with no `impl` methods. This must be verified by reading the actual file.

**Verification method:**
- Read `recode/resolve.rs` in full (340 lines)
- Check: Is there an `impl Resolve` block? What methods exist?
- Compare against `semantic/resolution.rs` — what methods does it have that recode is missing?
- Check if `resolve.rs` methods call into `namespace.rs` and `rib.rs` correctly

**Verify:**
- [ ] Does `Resolve` have methods, and are they complete?
- [ ] List methods present in `semantic/resolution.rs` but absent in `recode/resolve.rs`
- [ ] Check if `resolve_imports()` in `namespace.rs` is actually called from the resolver

### Step 2.2 — Verify RibStack wiring

The RibStack (3 namespaces: type/value/state) should be correctly used for scope management.

**Files:** `recode/rib.rs`, `recode/resolve.rs`

**Verify:**
- [ ] Are all 3 namespace scopes properly created/pushed/popped?
- [ ] Is RibStack integration complete, or are there gaps?

### Step 2.3 — Check name resolution entry points

- Where is name resolution called from in the pipeline?
- Does the resolver produce a `ResolvedDef` or similar output for the type checker?

**Verify:**
- [ ] Name resolution has a clear entry point
- [ ] Output feeds into type checker
- [ ] Error handling for unresolved names

---

## Workstream 3 — Type Checker Completeness & Coverage

**Agent:** `@debug-specialist` + `@tester`
**Files:** `recode/typechecker.rs`, `recode/error.rs`, `recode/ctx.rs`, `recode/store.rs`
**Estimated effort:** ~90 min

### Step 3.1 — Verify all 19 CompileErrorKind variants are actually raised

Search for each of the 19 variants and verify at least one code path raises it:

- TypeMismatch, BinaryOpType, UnaryOpType, IfCondNotBool, IfBranchMismatch
- CallArgCount, CallArgType, NotCallable, UnknownTypeName, UnresolvedName
- FieldAccessOnNonComposite, FieldNotFound, InitArgCount, InitArgType
- MethodNotFound, BindingTypeAnnotationMismatch, ReturnTypeMismatch, DuplicateFieldName

**Verification method:**
- Grep for each variant name in the codebase to find where it's constructed
- Count variants with zero construction sites (dead error variants)

**Verify:**
- [ ] Number of error variants that are actually raised
- [ ] List of potentially dead error variants (defined but never used)

### Step 3.2 — Identify missing error checks

Compare against the old type checker (`semantic/`) and against general type system requirements:

- Range checks for numeric literals (e.g., DCC address 0-10239)
- Overflow checks for integer operations
- Missing span attachment on certain errors
- Are there type errors that should exist but don't?

**Verify:**
- [ ] List of missing error kinds or checks compared to old type checker
- [ ] Any type safety gaps

### Step 3.3 — Verify TcSnapshot correctness

- Does TcSnapshot correctly map ALL expressions to types?
- Are there expressions that could be untyped after type checking?
- Is the snapshot used correctly downstream in HirBuilder?

**Verify:**
- [ ] TcSnapshot covers all expression NodeIds
- [ ] All type information is preserved for HirBuilder

### Step 3.4 — Assess test coverage for type errors

- Count existing tests in recode/ that exercise type error paths
- Identify high-significance untested error paths

**Verify:**
- [ ] Count of type error tests in recode/
- [ ] List of critical error paths without test coverage

---

## Workstream 4 — Diagnostics Completeness

**Agent:** `@reviewer` + `@debug-specialist`
**Files:** `recode/error.rs`, `recode/env.rs`, `diagnostic.rs`, `railc/src/render.rs`
**Estimated effort:** ~45 min

### Step 4.1 — Verify diagnostic bridge completeness

The recode pipeline produces `CompileError` and `LowerError`, which are supposed to be convertible to `crate::diagnostic::Diagnostic`. Verify:

- Check if every error variant maps to a proper `Diagnostic` (span + message + notes)
- Are any error variants missing span information?
- Do resolution errors have proper diagnostics?

**Verify:**
- [ ] All CompileErrorKind variants produce valid Diagnostic output
- [ ] All LowerError variants produce valid Diagnostic output
- [ ] No errors without spans (unless unrecoverable)

### Step 4.2 — Check error rendering

- `railc/src/render.rs` uses `ariadne` for pretty-printing
- Does it handle all diagnostic output correctly?
- Are there edge cases where the rendering panics or looks wrong?

**Verify:**
- [ ] ariadne rendering works for all error types
- [ ] No panics in the rendering path

### Step 4.3 — Assess structured error gap

- Old pipeline may have more structured error handling
- Check for error codes, severity levels, suggestions
- What's missing compared to best practice?

**Verify:**
- [ ] Assessment: does the recode pipeline need error codes/severity?
- [ ] Are there suggestions attached to diagnostics?

---

## Workstream 5 — HIR Lowering Correctness

**Agent:** `@debug-specialist` + `@code-explorer`
**Files:** `recode/hir.rs`, `recode/typechecker.rs`, `recode/store.rs`
**Estimated effort:** ~90 min

### Step 5.1 — Verify HirBuilder edge cases

HirBuilder is 1348 lines — substantial. Check for:

- Handling of nested blocks (blocks within blocks within blocks)
- Complex expression trees (deeply nested binary/unary ops)
- IntrinsicCall construction (all 24+ intrinsic variants)
- InitBody handling for top-level device instantiation
- CallGraph construction: are root procs correctly identified?
- Empty programs, programs with only startup blocks

**Verification method:**
- Read HirBuilder's `build_program()` and `build_block()` methods
- Search for `todo!()`, `unreachable!()`, `panic!()`, `unimplemented!()` in hir.rs
- Check for edge case handling (empty blocks, circular references)

**Verify:**
- [ ] Number of todo/unreachable/panic sites in hir.rs
- [ ] HirBuilder handles nested blocks correctly
- [ ] CallGraph correctly identifies all root procs
- [ ] InitBody generation is correct

### Step 5.2 — Verify HIR type correctness

- Do HirExpr kinds match the type information from TcSnapshot?
- Are there mismatches between expected types and constructed HIR?

**Verify:**
- [ ] HIR expressions carry correct type information
- [ ] No type information loss between TcSnapshot and HirProgram

### Step 5.3 — Assess test coverage

- Check for tests of HirBuilder itself (not just pass tests)
- Old pipeline likely has HIR tests that could be adapted

**Verify:**
- [ ] Count of HirBuilder tests (if any)
- [ ] Recommendation: critical tests to add

---

## Workstream 6 — Optimization Pass Verification

**Agent:** `@debug-specialist` + `@reviewer`
**Files:** `recode/passes/specialize.rs`, `recode/passes/const_fold.rs` (new, 214 lines),
         `recode/const_fold.rs` (old, 745 lines), `recode/optimizer.rs`,
         `recode/passes/dce.rs`, `recode/passes/inline.rs`, `recode/passes/allocate.rs`
**Estimated effort:** ~120 min **CRITICAL**

### Step 6.1 — Verify specialize pass incompleteness

The TODO comments in specialize.rs (lines ~5-15, ~300-320) state the specialization body is computed but NOT saved. This is the most critical finding. Verify:

- Read the full specialize.rs (326 lines)
- Trace the exact code path: where is the specialized body computed?
- Where SHOULD it be stored, and why isn't it?
- Is there a `todo!()` or `unreachable!()` at the missing save point?
- What would need to change in HirProgram/DefStore to support specialization?

**Verification method:**
- Read specialize.rs fully
- Trace: specialize creates Proc → computes new body → ??? (this is where it breaks)
- Check HirProgram's proc storage — can it hold multiple specializations of the same generic?
- Check DefStore's key structure — how would a MonoKey-based specialization be stored?
- Check if specialize tests exist and what they cover

**Verify:**
- [ ] Exact line where specialization result is lost
- [ ] What data structures need to change to support specialization
- [ ] Is there a workaround or does it require architecture changes?
- [ ] Confirm: does specialize compile (build) but do nothing at runtime?

### Step 6.2 — Verify const_fold duplication status

Two implementations exist:
1. `recode/const_fold.rs` (745 lines) — standalone entry point
2. `recode/passes/const_fold.rs` (214 lines) — pass-style

**Verification method:**
- Check optimizer.rs — which const_fold does it call?
- Grep for imports of const_fold across the recode module
- Check if `recode/const_fold.rs` is `pub mod` in mod.rs
- Check which one has the latest edits (git log)

**Verify:**
- [ ] Which const_fold is actually wired into the pipeline
- [ ] Is the old const_fold.rs genuinely dead code?
- [ ] Git history: which was written first? Was the pass version a refactor or rewrite?

### Step 6.3 — Verify fixpoint stability

The optimizer loop: allocate → const_fold → specialize → inline → dce

- Does the fixpoint loop always converge? (no infinite loops)
- Are there pass order dependencies that could cause oscillation?
- Do all passes correctly return `changed: bool`?

**Verification method:**
- Read `optimizer.rs` — check the fixpoint loop logic
- Verify each pass: allocate, const_fold, specialize, inline, dce all return `bool`
- Search for any pass that always returns `true` (would infinite-loop)
- Check for any passes that are order-dependent (allocate vs const_fold ordering)

**Verify:**
- [ ] Fixpoint loop has max iteration guard
- [ ] All passes return `changed` correctly
- [ ] No pass returns `true` unconditionally

### Step 6.4 — Verify individual pass quality

- DCE: does it actually eliminate dead code? Are there tests? (3 test functions)
- Inline: does it have tests? (7 test functions) Does apply() work correctly?
- Allocate: does HW allocation produce valid assignments? (4 test functions)

**Verify:**
- [ ] DCE correctness (does it remove unused bindings?)
- [ ] Inline correctness (are calls replaced without corruption?)
- [ ] Allocate correctness (are HW pins valid?)
- [ ] All passes build without warnings

---

## Workstream 7 — EXRAIL Lowering Correctness

**Agent:** `@researcher` + `@debug-specialist`
**Files:** `recode/exrail/lower.rs`, `recode/exrail/render.rs`, `recode/exrail/types.rs`
**Estimated effort:** ~90 min

### Step 7.1 — Verify HIR → EXRAIL lowering completeness

Lower.rs is 1030 lines with multi-pass lowering. Verify:

- Does every HirExprKind have a corresponding lowering path?
- Check each `lower_*` function for correctness
- Are there HirExpr variants that are NOT handled in lowering?
- Does the lowering handle all IntrinsicCall variants?
- Check error handling: are errors detected and reported, or silently ignored?

**Verification method:**
- Read lower.rs's main `lower_to_exrail()` function and trace the flow
- Identify all `lower_*` sub-functions
- Search for `unimplemented!()`, `todo!()`, `unreachable!()` in lower.rs
- Cross-reference HirExprKind variants against lowering paths

**Verify:**
- [ ] All HirExprKind variants handled in lowering
- [ ] All IntrinsicCall variants handled in lowering
- [ ] Error paths are properly covered (LowerError variants)
- [ ] No silent data loss or truncation

### Step 7.2 — Verify field extraction functions

Lower.rs uses helper functions for field extraction:
- extract_vpin, extract_dcc_addr, extract_dcc_subaddr, extract_angle
- extract_loco_id, extract_string, parse_profile, eval_int_i64

Check each for correctness:
- Do they handle malformed data gracefully?
- Do they report appropriate errors?
- Are there edge cases (overflow, out-of-range, missing fields)?

**Verify:**
- [ ] All extract_* functions produce appropriate LowerError on failure
- [ ] Range checking is enforced (e.g., DccAddress 0-10239)
- [ ] No panics from extract functions

### Step 7.3 — Verify lowering edge cases

- Sequences with IDs outside 1-32767 range
- Routes with missing targets
- Automations with invalid triggers
- Empty programs (no procs, no init bodies)
- Programs with only startup blocks

**Verify:**
- [ ] SequenceId bounds checking works
- [ ] No panics on edge case inputs
- [ ] Lower errors are collected (Vec<LowerError>) not short-circuiting

### Step 7.4 — Verify rendering correctness

`render.rs` (802 lines) produces C++ header output. Verify:

- Does the output compile as valid C++?
- Are there known rendering bugs?
- Are there any TODOs for missing rendering paths?

**Verify:**
- [ ] render.rs produces valid C++ output
- [ ] All ExrailStmt variants have rendering code
- [ ] No TODO/panic in rendering

---

## Workstream 8 — EXRAIL IR Coverage

**Agent:** `@code-explorer` + `@researcher`
**Files:** `recode/exrail/ir.rs`, `recode/exrail/render.rs`, `recode/exrail/types.rs`
**Estimated effort:** ~45 min

### Step 8.1 — Verify EXRAIL command coverage

Compare EXRAIL IR types against DCC-EX CommandStation EXRAIL documentation:

- ExrailDefinition: 12 variants — are there more DCC-EX definition types?
- ExrailStmt: 18 variant groups — are there more DCC-EX commands?
- IfCondition: 24 variants — comprehensive?
- EventTrigger: 23 variants — comprehensive?
- Check src/tests/ for EXRAIL test programs that might exercise uncovered IR

**Verification method:**
- Cross-reference ir.rs type definitions against DCC-EX EXRAIL reference
- Search web or docs directory for DCC-EX EXRAIL command list
- Identify any gaps

**Verify:**
- [ ] ExrailDefinition variants cover all DCC-EX definition commands
- [ ] ExrailStmt variants cover all DCC-EX statement commands
- [ ] IfCondition events cover all DCC-EX condition types
- [ ] EventTrigger events cover all DCC-EX trigger types

### Step 8.2 — Verify newtype invariants

`types.rs` defines checked newtypes (SequenceId, VPin, DccAddress, etc.)
- Verify each newtype's range constraint matches DCC-EX specification
- Check for missing newtypes that should exist
- Check that construction paths enforce invariants

**Verify:**
- [ ] All newtype constraints are correct per DCC-EX spec
- [ ] No value can be constructed outside valid range
- [ ] Missing newtypes identified

---

## Workstream 9 — Pipeline Data Flow Integration

**Agent:** `@code-explorer` + `@debug-specialist`
**Files:** `recode/` (all files), `railc/src/main.rs`, `railc/src/lib.rs`
**Estimated effort:** ~90 min

### Step 9.1 — Map the exact missing integration points

The Phase 0 finding states there is NO `RecodeSession::compile()` or equivalent. Verify:
- Is there any public function that runs the full recode pipeline?
- What is the closest thing to a complete pipeline entry point?
- What would `RecodeSession::compile()` need to look like?

**Verification method:**
- Search for any `pub fn compile` in recode/
- Check `lib.rs` for re-exports of recode modules
- Check `railc/src/main.rs` — does it reference recode at all?
- Build an explicit map: what calls what from parse → render

**Verify:**
- [ ] Is there ANY end-to-end entry point in recode/?
- [ ] If not, exactly which functions need to be called in sequence?
- [ ] What is the gap: just a missing orchestrator, or missing component wiring?

### Step 9.2 — Determine integration effort

Based on the gap analysis, estimate:
- How many lines of glue code needed for end-to-end compilation?
- What new types or interfaces are needed?
- What tests are needed for the integrated pipeline?

**Verify:**
- [ ] Estimated lines of glue code for integration
- [ ] List of new public API functions needed
- [ ] Integration test requirements

### Step 9.3 — Check CLI readiness

- Can railc be easily switched to use the recode pipeline?
- Would a feature flag or command-line flag work?
- What changes to `railc/src/main.rs` are needed?

**Verify:**
- [ ] Assessment of CLI integration difficulty
- [ ] Recommendation for CLI change approach

---

## Workstream 10 — Additional Issues Detection

**Agent:** `@reviewer`
**Files:** `recode/` (all files), `railc/src/`
**Estimated effort:** ~60 min

### Step 10.1 — Dead code detection

- Verify old `recode/const_fold.rs` is genuinely dead
- Check for other unused functions, imports, or modules
- Run `cargo build` and check for dead_code warnings

**Verification method:**
- Search for imports of `recode::const_fold::*` across the codebase
- Search for `#[allow(dead_code)]` annotations
- Run `cargo build -p rail-core 2>&1 | grep -i "warning"`
- Run `cargo build -p railc 2>&1 | grep -i "warning"`

**Verify:**
- [ ] Compiler warning count
- [ ] Dead code identified
- [ ] `#[allow(dead_code)]` locations documented

### Step 10.2 — Debug-only guards assessment

- `IdVec` has `#[cfg(debug_assertions)] pub assigned: bool`
- Check if this could mask bugs in release builds
- Check for other `#[cfg(debug_assertions)]` or `debug_assert!()` patterns

**Verify:**
- [ ] List of debug-only validation that could hide bugs in release
- [ ] Risk assessment per instance

### Step 10.3 — String-based error handling

- AllocateResult errors `Vec<String>` instead of structured errors
- Check for other string-based error patterns
- Risk: hard to match on string errors, easy to produce low-quality messages

**Verify:**
- [ ] List of string-based error paths
- [ ] Recommendation for structured alternatives

### Step 10.4 — Code quality concerns

- Check for unwrap()/expect() usage (per Rust conventions, these should have meaning)
- Check for excessively long functions (>50 lines)
- Check for deeply nested code
- Check for commented-out code
- Check for missing documentation (pub items without doc comments)

**Verify:**
- [ ] unwrap/expect count and severity
- [ ] Functions >50 lines identified
- [ ] Missing documentation on public items

---

# Phase B: Report Assembly

**Agent:** `@writer` (or `@default-executor`)
**Files:** `REPORT.md`
**Estimated effort:** ~60 min

### Step B.1 — Compile verified findings

For each finding from Phase A:
- Use the ACTUAL verification results (not speculative)
- Assign severity: CRITICAL, HIGH, MEDIUM, LOW, INFO
- Include: description, affected files, impact, recommendation
- Include verification method and confidence level

### Step B.2 — Build summary table

```
| # | Area | Findings | Critical | High | Med | Low | Info |
|---|------|----------|----------|------|-----|-----|------|
| 1 | Parser | ... | 0 | 1 | 2 | 1 | 0 |
| 2 | Name resolution | ... | 0 | 1 | 0 | 0 | 0 |
| ... | ... | ... | ... | ... | ... | ... | ... |
```

### Step B.3 — Add action recommendations

For each CRITICAL and HIGH finding, provide:
- Recommended fix approach
- Estimated difficulty (easy/medium/hard)
- Dependencies on other fixes

---

# Phase C: Deliver to User

**Agent:** (human-in-the-loop handoff)

### Step C.1 — Present REPORT.md

Return control to the user with:
- The completed REPORT.md
- A summary of key findings
- Request for discussion on approaches to fixes
- Request for confirmation of suspected bugs

### Step C.2 — Wait for user input

The user will:
1. Review the report
2. Discuss approaches
3. Confirm or refute specific bugs
4. Prioritize fixes
5. Give the go-ahead to start fixing

Phase 3+ begins after discussion.

---

## Success Criteria

- [ ] All 10 workstreams produce verified findings (not just research assumptions)
- [ ] Each finding has a confidence level and verification method
- [ ] REPORT.md has severity ratings for every finding
- [ ] Summary table provides at-a-glance overview
- [ ] Actionable recommendations for each CRITICAL/HIGH finding
- [ ] Report is returned to user for discussion
- [ ] `cargo build -p rail-core` passes (no diagnostic changes during verification)

---

## Test Plan

| Phase | Verification |
|-------|-------------|
| Phase A | Each workstream step produces concrete code observations, not assumptions |
| Phase B | REPORT.md contents match verified findings |
| Phase C | User receives report and can discuss approaches |

---

## Rollback Plan

Phase 2 is read-only analysis. No code is modified. Rollback is not needed. If a verification step proves infeasible (e.g., missing reference material for EXRAIL comparison), document the gap and flag in the report.

---

## File Summary

| # | File | Change | Est. Lines |
|---|------|--------|-----------|
| 1 | `.planning/ultrawork/PLAN.md` | This plan — overwrites old inline-pass plan | ~400 |
| 2 | `.planning/ultrawork/REPORT.md` | New — comprehensive audit report | ~500-800 |
| | **Total deliverable** | | **~500-800 lines in REPORT.md** |

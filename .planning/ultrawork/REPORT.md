# UltraWork Report

**Task:** Full review of the recode pipeline — parser, name resolution, type checker, diagnostics, HIR lowering, optimization passes, EXRAIL lowering, EXRAIL IR coverage, pipeline data flow, and additional issues.

**Iterations:** 1
**Date:** 2026-07-11
**Result:** COMPLETED (Verification Phase A) — see Phase C for human discussion before fix execution

## Summary of Findings

| Severity | Count | Key Items |
|----------|-------|-----------|
| 🔴 CRITICAL | 12 | Missing `if`/`else` parsing; call graph block bug; specialize pass TODO outdated; const_fold BindRef panic; no end-to-end entry point; diagnostics bridge missing; 2 dead error variants; 5 panic paths in library code; dead const_fold.rs file |
| 🟠 HIGH | 14 | No actor/state namespace; no circular import detection; wildcard imports ignore visibility; ReturnTypeMismatch never raised; DCC address lost in Loco→Roster; Loco intrinsics ignore device; string-based HW errors; 6 `.expect()` panic paths; outdated specialize TODO comment; 11 missing `#[must_use]` on store |
| 🟡 MEDIUM | 12 | Only 3 type checker tests; notes infrastructure dead code; silent ResolvedKind loss; composite methods not type-checked; named field ref silent fallback; implicit-loco device ignoring; MonoCtx O(n) cache; 7 panic-as-invariant points; no integration tests; no partial error recovery |
| 🟢 LOW | 10 | Two const_fold impls (dead code); misleading TypeMismatch usage; O(n²) named field lookup; `i64::MIN` sentinel convention; consumed seq IDs on error; undefined HashMap iteration for import conflicts; some missing doc comments |
| ℹ️ INFO | 9 | No unsafe code in recode; no `todo!()` found; EXRAIL IR fixes 4 old codegen bugs; all 18 newtypes range-checked; IfCondition coverage complete (24 variants); EventTrigger coverage complete (23 variants); rendering verified across all types; naming conventions consistent; good must_use coverage on ctx/namespace/id_vec |

---

## Workstream 1 — Parser Completeness & Error Recovery

### 🔴 CRITICAL: `if`/`else` expressions NOT parsed
- **File:** `rail-core/src/parser/expr.rs`
- **Finding:** Despite `Token::If`, `Token::Else`, and `ExprKind::If` all being defined in `ast.rs`, neither token is referenced anywhere in the 14 parser files. The `atom_parser_inner()` has no `if` branch. Any Rail source using `if` will fail at parse time.
- **Impact:** The entire `if`/`else` language feature is structurally defined (AST, type checker, HIR, all downstream passes) but DEAD at the parsing stage — nothing can reach it.
- **Recommendation:** Add `if`/`else` parsing to `expr.rs` parser combinator chain.

### 🔴 CRITICAL: Float literals unparseable
- **File:** `rail-core/src/lexer.rs`, `rail-core/src/parser/expr.rs`
- **Finding:** `Literal::Float(f64)` exists in the AST, full float support in type checker and const folding, but no float token in the lexer and no float branch in `literal_parser()`. An `#[ignore = "Float literals not yet supported by the parser"]` test confirms this is known.
- **Impact:** Float constants can only exist from compiler-internal sources. User code cannot create float values.
- **Recommendation:** Add float token to lexer (f64 regex pattern) and float literal to parser.

### 🟡 MEDIUM: No error recovery in any parser
- **Files:** All 14 files under `rail-core/src/parser/`
- **Finding:** Zero uses of chumsky's `recover()` combinator. Every syntax error aborts the entire parse immediately.
- **Impact:** A file with 10 syntax errors reports only the first one per compile attempt. Poor iterative editing UX.
- **Recommendation:** Add `recover()` combinators to major parser entry points (program, proc, statement, expression).

### 🟡 MEDIUM: Missing arithmetic operators `*`, `/`, `%`
- **File:** `rail-core/src/ast.rs` (BinaryOp enum)
- **Finding:** `BinaryOp` only has `Add` and `Sub`. `Token::Star` exists but is used exclusively for wildcard imports.
- **Impact:** No multiplication, division, or modulo operations available.
- **Recommendation:** Add `Mul`, `Div`, `Rem` operator tokens and parser branches.

### 🟢 LOW: `Token::Error` bypasses lex validation
- **File:** `rail-core/src/lexer.rs` — `token_stream()` function
- **Finding:** Wraps `lex()` (not `lex_with_errors()`), so invalid characters produce cryptic chumsky errors instead of structured `LexError`.
- **Recommendation:** Use `lex_with_errors()` path or add structured error conversion.

### ℹ️ INFO: Zero panic paths in production parser code
- All combinator patterns are correct (no left recursion, no infinite loops, no missing semicolons).
- Orphaned keyword tokens `for`, `impl`, `layout`, `pin` are lexed but unparseable (deferred features).

---

## Workstream 2 — Name Resolution Gaps

### 🔴 CRITICAL: No actor/state namespace
- **File:** `recode/resolve.rs` (no `walk_actor()` or state ribs present)
- **Finding:** The recode `Resolve` struct has no `walk_actor()`, no state rib stack, no state namespace resolution. Actor state references like `transition to StateA` will silently fail to resolve.
- **Impact:** Any actor definition in Rail source will produce "cannot find `StateA`" errors or incorrect behavior.
- **Recommendation:** Add state namespace (third rib stack) and `walk_actor()`/`resolve_state_ref()` methods to `Resolve`.

### 🔴 CRITICAL: No circular import detection
- **File:** `recode/env.rs` lines 446-514
- **Finding:** The `resolve_imports()` function passes flat over the module tree with no circular dependency detection. Old pipeline uses a `HashSet<PathBuf>` `loading` set to detect cycles.
- **Impact:** Circular imports between modules will cause infinite recursion (stack overflow) instead of a clean error.
- **Recommendation:** Add `loading: &mut HashSet<PathBuf>` tracking to `resolve_imports()`.

### 🟠 HIGH: Wildcard imports ignore visibility
- **File:** `recode/namespace.rs` — `lookup_type_imports()` / `lookup_proc_imports()` (lines 159-205)
- **Finding:** Wildcard imports (`use module::*`) import everything regardless of `pub`/`private`. Only `Selected` imports have visibility checks.
- **Impact:** Private items from other modules become accessible, violating encapsulation.
- **Recommendation:** Add visibility filtering to wildcard import resolution, mirroring old pipeline's behavior.

### 🟠 HIGH: No import name conflict detection
- **File:** `recode/namespace.rs` — `insert_import()` (lines 64-69)
- **Finding:** When two modules both export `foo`, importing both via wildcard silently picks whichever HashMap iteration order resolves first. Non-deterministic.
- **Impact:** Non-deterministic import resolution — same code may resolve differently across runs.
- **Recommendation:** Add conflict detection in `insert_import()` or at resolve time.

### 🟡 MEDIUM: No scope-based type name resolution
- **File:** `recode/resolve.rs` (no `type_ribs` equivalent)
- **Finding:** Types are resolved through `Namespace` only (module-level). There's no mechanism for user-defined type aliases or nested type declarations to shadow in inner scopes. The old resolver has `type_ribs` for this.
- **Impact:** Design limitation — may prevent some language features (local type aliases, generics in future).
- **Recommendation:** Document as intentional design choice. Add type ribs if scope-based types become needed.

### 🟢 LOW: No `super`/relative path handling
- **File:** `recode/env.rs` — `resolve_path_by_segments()` (lines 516-524)
- **Finding:** All import paths are treated as root-relative. No support for `super::module::Item` relative paths.
- **Recommendation:** Add relative path resolution (strip prefix segments).

---

## Workstream 3 — Type Checker Coverage

### 🔴 CRITICAL: `ReturnTypeMismatch` never raised — proc return types unchecked
- **File:** `recode/typechecker.rs` lines 101-114
- **Finding:** `check_proc()` infers the block body but never compares its return type against the procedure's declared `ret_ty`. A proc declaring `fn foo() -> Int { ... }` returning a `Bool` passes type checking silently.
- **Impact:** Return type annotations are effectively cosmetic — the type checker accepts any return value regardless of the declared return type.
- **Recommendation:** After `infer_block()` in `check_proc()`, compare the inferred type against `proc_def.ret` and emit `ReturnTypeMismatch` if they differ.

### 🔴 CRITICAL: Only 3 type checker tests
- **File:** `recode/typechecker.rs` lines 612-684 (test module)
- **Finding:** Only 3 test functions exist, all for named device initialization. Nothing tested for: binary ops, unary ops, if expressions, procedure calls, method calls, field access, blocks, positional init, call arg errors, type annotations, error accumulation.
- **Impact:** Extremely low test coverage for a core compiler pass. Any refactoring risk is very high.
- **Recommendation:** Add parametric test coverage for each error variant and each expression type. Minimum 20+ tests.

### 🟡 MEDIUM: Silent `ResolvedKind` loss for unrecognized device methods
- **File:** `recode/typechecker.rs` lines 295-299
- **Finding:** When `receiver_ty` is `Ty::Device(_)` and `DeviceMethod::from_name()` returns `None`, no `ResolvedKind` is inserted into the snapshot. The HirBuilder would `panic!()` when it can't find a resolution.
- **Impact:** Latent panic path. Currently unreachable (all device methods have `from_name` entries) but fragile.
- **Recommendation:** Add a fallthrough case that inserts at least a default resolution, or pushes an error.

### 🟢 LOW: Misleading `TypeMismatch` usage
- **File:** `recode/typechecker.rs` line 442
- **Finding:** When a type cannot be constructed with `new`, the error says `TypeMismatch { expected: Ty::Error, found: comp_ty }`. "Expected Error" is confusing.
- **Recommendation:** Add a dedicated `TypeNotConstructable` error variant.

### ℹ️ INFO: Equality-based type inference
- All type comparisons use `==` — no type variables, constraints, or Hindley-Milner style unification. This is an intentional design choice for Rail's simple type system.

---

## Workstream 4 — Diagnostics Bridge & Error Rendering

### 🔴 CRITICAL: No `From<CompileError>` or `From<LowerError>` for `Diagnostic`
- **File:** `rail-core/src/diagnostic.rs` (lines 27-65)
- **Finding:** `diagnostic.rs` has `From` impls for old pipeline errors (`ResolutionError`, `TypeError`, old `LowerError`, `LexError`) but zero impls for recode `error::CompileError` or `error::LowerError`.
- **Impact:** The entire recode pipeline's structured error information (variants, spans, kinds) is inaccessible to the CLI renderer. Errors cannot be displayed to users.
- **Recommendation:** Add `From<CompileError>` and `From<LowerError>` impls in `diagnostic.rs`.

### 🔴 CRITICAL: No `Display` impls for recode error types
- **File:** `recode/error.rs`
- **Finding:** Both `CompileError` and `LowerError` (and their Kind enums) have no `Display` implementation — only `Debug`. The old pipeline types all have `Display`.
- **Impact:** Even if errors could reach the renderer, they'd display as unreadable `Debug` output.
- **Recommendation:** Add `Display` impls for `CompileErrorKind` (19 variants), `LowerErrorKind` (6 variants), `CompileError`, and `LowerError`.

### 🔴 CRITICAL: Resolution errors are freeform strings
- **File:** `recode/resolve.rs` lines 331-338
- **Finding:** When a name can't be resolved, the code creates a `Diagnostic` directly with `format!("cannot find `{name_str}` in this scope")` instead of using a structured `CompileErrorKind::UnresolvedName` variant.
- **Impact:** Resolution errors are opaque strings. Tools cannot programmatically distinguish "unresolved name" from "private import" without string matching.
- **Recommendation:** Convert resolution diagnostics to use `CompileErrorKind::UnresolvedName` (which already exists in `error.rs`!).

### 🔴 CRITICAL: `TcResult<T> = Result<T, ()>` — error type erased
- **File:** `recode/typechecker.rs` line 23
- **Finding:** The type checker uses `Result<T, ()>` as its return type. Specific error information is accumulated by side-effect in `ctx.errors` rather than returned through the type system.
- **Impact:** Error producers cannot signal which error occurred to their callers. The type system provides no guarantees about error handling.
- **Recommendation:** Consider whether this is intentional (batch error collection pattern). If so, document it.

### 🟠 HIGH: Notes infrastructure entirely dead code
- **File:** `recode/error.rs` — `with_note()` method, `notes: Vec<String>` fields
- **Finding:** Zero call sites use `with_note()` in the recode pipeline. All 39 `CompileError::new()` calls initialize empty notes vectors.
- **Impact:** Either remove the dead code or add notes to at least the major error variants (type mismatch details, candidate suggestions).

### 🟠 HIGH: HW allocation uses string-based errors
- **File:** `recode/passes/allocate.rs` line 57, `recode/hw/allocator.rs` lines 43, 69
- **Finding:** Hardware allocation errors are stored as `Vec<String>` — no span, no structured kind, no diagnostic bridge.
- **Impact:** Convert to `LowerError` or a dedicated `AllocationError` type with proper span and kind.

### 🟠 HIGH: CLI hardcoded to old pipeline
- **File:** `railc/src/main.rs`
- **Finding:** `main.rs` only imports `rail_core::semantic::session::CompileError`. No recode pipeline integration exists.
- **Recommendation:** Add `--recode` CLI flag and a second compile path.

---

## Workstream 5 — HIR Lowering (HirBuilder)

### 🔴 CRITICAL: Call graph misses Block expressions in expression positions
- **File:** `recode/hir.rs` — `for_children_mut()` at line 1069, `collect_calls_from_expr()` at lines 1241-1248
- **Finding:** `for_children` handles `HirExprKind::Block` as `_ => {}` (no-op). Expression-position blocks (if-branches, block-valued let-bindings, block terminators) are never descended into for call graph construction. Calls inside these blocks are not registered.
- **Impact:** DCE, inline analysis, and any pass relying on the call graph will have incomplete information for any procedure using if-expressions with block branches or block expressions in value positions.
- **Recommendation:** `for_children_mut` should descend into `Block(HirBlock)` by applying itself to the block's exprs/stmts. Or add a separate `collect_calls_from_hir_block()` call.

### 🟡 MEDIUM: Composite-internal proc methods not type-checked or lowered to HIR
- **File:** `recode/typechecker.rs` line 94, `recode/hir.rs` line 677
- **Finding:** Composite method bodies are allocated in `DefStore`, declared in namespace, and walked by name resolution — but NOT type-checked and NOT lowered to HIR. They hit `_ => {}` in both passes.
- **Impact:** Composite methods (procs defined inside `composite` blocks) have no semantic analysis.
- **Recommendation:** Add composite method body checking in both `typechecker.rs` and `hir.rs`.

### 🟡 MEDIUM: Named field ref silent fallback
- **File:** `recode/hir.rs` lines 1044-1049
- **Finding:** `FieldValue::Ref` that cannot be resolved silently falls back to `Value::Unit` with no diagnostic emitted.
- **Impact:** Mis-wired field references silently produce wrong EXRAIL output.
- **Recommendation:** Push a diagnostic when `FieldValue::Ref` resolution fails.

### 🟢 LOW: 7 `panic!()`/`expect()` calls for invariant violations
- **File:** `recode/hir.rs` lines 655, 662, 701, 816, 828, 846, 910
- **Finding:** HirBuilder panics on missing resolution info instead of producing error HIR nodes. Currently guarded by type checker contract, but any gap causes a crash.
- **Recommendation:** Convert to `Ty::Error` fallthrough with a diagnostic rather than panicking.

---

## Workstream 6 — Optimization Passes

### 🔴 CRITICAL (FIXED): specialize.rs TODO is outdated — pass IS functional
- **File:** `recode/passes/specialize.rs` lines 72-78
- **Finding:** The TODO comment lists 6 missing items, but ALL 6 are actually implemented:
  1. Body IS saved to proc storage (line 126)
  2. Id IS created (line 124)
  3. Added to HirProgram (line 126)
  4. ProcDef created in DefStore (lines 112-118)
  5. MonoKey cache IS used (lines 94-96)
  6. substitute functions exist (lines 245-326)
- **Impact:** Misleading comment could cause maintainers to think the pass is broken when it isn't.
- **Recommendation:** Delete the outdated TODO comment block.

### 🟠 HIGH: const_fold `ctx.env[bind]` panics on param BindRef
- **File:** `recode/passes/const_fold.rs` lines 111-113
- **Finding:** `ctx.env[bind]` uses `HashMap`'s `Index` trait, which **panics** if the key is not present. Parameter bindings are never added to `env` (only const-foldable binding statements and init bodies are). Any `BindRef` referencing a parameter will panic.
- **Trigger:** Any generic procedure with parameters, running const_fold before specialize (which is the default order in `optimizer.rs`).
- **Impact:** Unconditional panic on any program with parameterized procedures.
- **Recommendation:** Replace `ctx.env[bind]` with `ctx.env.get(bind).cloned()` and skip the fold on `None`.

### 🟠 HIGH: Duplicate const_fold — standalone file is dead code
- **File:** `recode/const_fold.rs` (745 lines, commented out in mod.rs)
- **Finding:** Two const_fold implementations exist. The standalone version (commented out in `mod.rs:1`) references `ProcHir` which doesn't exist — would fail to compile if uncommented. The pass version (`passes/const_fold.rs`, 214 lines) is properly wired and more comprehensive.
- **Impact:** 745 lines of dead code with 24 dead test functions. Confusing for maintainers.
- **Recommendation:** Delete `recode/const_fold.rs` and uncomment `//pub mod const_fold;` line (if needed) or confirm it's truly dead.

### 🟢 LOW: specializes.rs MonoCtx uses O(n) cache
- **File:** `recode/passes/specialize.rs` — `MonoCtx` struct
- **Finding:** Cache is `Vec<(MonoKey, Id<ProcDef>)>` with linear `find()` scan.
- **Impact:** O(n) lookup for each specialization decision — acceptable for typical program sizes but could slow down large programs.
- **Recommendation:** Replace with `HashMap<MonoKey, Id<ProcDef>>` when performance matters.

### ✅ PASS: Fixpoint loop correctness
- Pass order: allocate → (const_fold → specialize → inline → dce)*
- All passes return `bool` (changed flag)
- All passes are monotonic (reduce complexity with each iteration)
- Guaranteed termination (finite expression pool, strictly simplified each iteration)

### ✅ PASS: DCE pass correctness
- Correct worklist-based liveness analysis
- Handles `launch`/`fork`/`send` with proper call-target liveness
- Startup proc, Route/Automation procs, and instantiated device methods are roots

---

## Workstream 7 — EXRAIL Lowering

### 🔴 CRITICAL: `UnloweredDevice` error variant never emitted
- **File:** `recode/error.rs` line 152, `recode/exrail/lower.rs` lines 71-73
- **Finding:** `UnloweredDevice` is defined as a `LowerErrorKind` variant but `lower_init_bodies()` uses `continue` (silent skip) instead of pushing the error when a device init body doesn't fold to a constant.
- **Impact:** Devices that fail to constant-fold are silently dropped from the EXRAIL output with no diagnostic.
- **Recommendation:** Push `LowerError::new(LowerErrorKind::UnloweredDevice, ...)` instead of silent `continue`.

### 🔴 CRITICAL: `UnlowerableExpression` error variant never emitted
- **File:** `recode/error.rs` line 156, `recode/exrail/lower.rs`
- **Finding:** `UnlowerableExpression` is defined but never referenced anywhere in `lower.rs`. The catch-all at line 395 uses a hardcoded string "expression not yet supported".
- **Impact:** Dead error variant. Non-const expressions in statement position produce inconsistent error reporting.
- **Recommendation:** Use `LowerErrorKind::UnlowerableExpression` instead of the hardcoded string.

### 🔴 CRITICAL: DCC address lost in Loco→Roster lowering
- **File:** `recode/exrail/lower.rs` lines 204-222
- **Finding:** When lowering `DeviceKind::Loco` to `ExrailDefinition::Roster`, the DCC address from `fields[0]` is completely ignored. Instead, an auto-incremented LocoId (starting at 1) is assigned. A loco defined as `loco(42)` gets roster ID 1, losing the actual DCC address 42.
- **Impact:** Functional correctness bug — loco DCC addresses are silently discarded. The generated EXRAIL will assign wrong loco IDs.
- **Recommendation:** Extract `fields[0]` as a `DccAddress` and pass it to the `Roster` definition, or store it as `Roster.id`.

### 🟡 MEDIUM: Field extraction silently returns defaults on failure
- **File:** `recode/exrail/lower.rs` — `extract_vpin`, `extract_dcc_addr`, `extract_dcc_subaddr`, `extract_angle`, `extract_loco_id`, `extract_string`, `parse_profile`
- **Finding:** All field extraction functions return default values on failure (e.g., `VPin::new_checked(0)`, `Speed::new_checked(0)`) without pushing any error to `ctx.errors`.
- **Impact:** Invalid device field values produce wrong EXRAIL output with no diagnostic.
- **Recommendation:** Push a `LowerError` from each extraction function on failure, or return `Option` and have the caller push the error.

### 🟡 MEDIUM: Loco intrinsics ignore device
- **File:** `recode/exrail/lower.rs` — LocoForward, LocoReverse, LocoStop, LocoSetSpeed
- **Finding:** These intrinsic calls use `LocoCommand::Fwd/Rev/Stop/SetSpeed` (implicit current loco) instead of `ExplicitLocoCommand::Fwd/Rev/Stop/SetSpeed` (explicit named loco). Only LocoFunctionOn/LocoFunctionOff correctly use explicit loco.
- **Impact:** For multi-loco programs, these commands will operate on the wrong loco.
- **Recommendation:** Map to `ExplicitLocoCommand` variants instead, resolving the device's `LocoId` from `loco_map`.

### 🟠 HIGH: `launch`/`fork`/`send` emit `NotYetSupported`
- **File:** `recode/exrail/lower.rs` lines 350, 356, 363
- **Finding:** Concurrent execution statements (`launch`, `fork`, `send`) hit `NotYetSupported`. These are critical for automation workflows.
- **Impact:** Any Rail program using concurrent execution cannot be compiled through the recode pipeline.
- **Recommendation:** Deferred per design scope. Document as known limitation.

---

## Workstream 8 — EXRAIL IR Coverage

### 🟢 LOW: SignalH definition variant missing
- **File:** `recode/exrail/ir.rs` lines 55-120
- **Finding:** The old codegen has `Definition::SignalH { id, pin }` for Signal-H type signals. The recode IR has no corresponding `ExrailDefinition` variant.
- **Impact:** Signal-H type signals cannot be defined in the recode pipeline.
- **Recommendation:** Add `ExrailDefinition::SignalH { signal_id, vpin }` variant.

### ℹ️ INFO: HIR→EXRAIL bridge incomplete (12 of 60+ commands)
- **Finding:** The recode IR supports 60+ EXRAIL command variants across 20 groups, but only 12 `IntrinsicCall` variants exist to bridge HIR. Commands like `DccCommand::ReadLoco`, `ConsistCommand::Break`, `OutputCommand::Print`, etc. have no compilation path from HIR.
- **Impact:** The IR is structurally complete, but the lowering pipeline can only produce ~20% of the available command types.
- **Recommendation:** This is by design — the remaining commands will need HIR support when user-facing language features require them.

### ℹ️ INFO: Recode fixes 4 old codegen bugs
1. `OnRed(TurnoutId)` → should be `SignalId` ✓
2. `OnActivate(VPin)` → should be `DccAddress + DccSubaddr` ✓  
3. `Reserved(VPin)` → should be `BlockId` ✓
4. `Timeout(u32)` → should be parameterless ✓

### ℹ️ INFO: All 18 newtypes range-checked
- All have `new()` (returns `Option`) and `new_checked()` (panics on invalid).
- Consistent usage throughout IR types — no raw integers in statement fields.

---

## Workstream 9 — Pipeline Data Flow Integration

### 🔴 CRITICAL: No end-to-end entry point
- **Finding:** The recode pipeline has all structural components but NO orchestration function equivalent to `semantic::Session::compile()`. The modules are individual APIs that must be called in sequence by hand.
- **Impact:** The recode pipeline cannot be invoked as a complete compiler.
- **Recommendation:** Create `recode/compile.rs` with a `RecodeSession` struct and `compile()` method (~80-100 lines).

### 🔴 CRITICAL: No stdlib loading
- **Finding:** The recode pipeline never parses or registers the 5 stdlib `.rail` files (prelude, turnout, sensor, signal, loco). No `import prelude::*` support.
- **Impact:** Any Rail file using stdlib imports will fail at name resolution in recode.
- **Recommendation:** Add stdlib module loading to `Env::build()` or to the `RecodeSession::compile()` orchestrator (~40 lines).

### 🟡 MEDIUM: Recode vs old pipeline coexistence
- **Finding:** Both pipelines can coexist safely. `recode` is a sibling module of `semantic`, `optimizer`, `codegen` in `lib.rs:60`. No name conflicts at module level. Only `ExrailProgram` has homonyms but in different submodules.
- **Recommendation:** Add a `--recode` flag to the CLI for side-by-side comparison.

---

## Workstream 10 — Additional Issues Sweep

### 🔴 CRITICAL: `recode/const_fold.rs` is dead code (745 lines)
- **File:** `recode/const_fold.rs` — `//pub mod const_fold;` in `recode/mod.rs:1`
- **Finding:** Entire 745-line file is not compiled. References `ProcHir` which doesn't exist. 24 test functions inside are also dead.
- **Recommendation:** Delete the file.

### 🔴 CRITICAL: 5 panic paths in library code
- **Files:**
  - `recode/typechecker.rs:182` — `panic!("resolver should have resolved every path expression")`
  - `recode/hir.rs:816-819` — `panic!("Path must resolve to ProcRef or BindRef")`
  - `recode/passes/allocate.rs:81` — `.expect("VPIN overflow")` (user-triggerable)
  - `recode/rib.rs:60,68,77` — 3 `.expect()` calls on scope tracking
  - `recode/error.rs:213-227` — 5 `ResolvedKind` accessors that panic on mismatch
- **Finding:** Library code panics in production on user-controllable input paths. The compile should produce diagnostics, not crash.
- **Recommendation:** Convert each to return `Option` or produce an error diagnostic instead of panicking.

### 🟠 HIGH: 11 missing `#[must_use]` on store methods
- **File:** `recode/store.rs`
- **Finding:** Only 4 of 15 return-value methods have `#[must_use]`. Missing on: `allocate_comp`, `allocate_proc`, `allocate_bind`, `insert_proc`, `insert_comp`, `insert_bind`, `allocate_device`, `insert_device`, `device`, `device_ids`, `comp_ids`.
- **Recommendation:** Add `#[must_use]` to all return-value functions.

### 🟠 HIGH: `device()` and `comp_ids()` never called
- **File:** `recode/store.rs` lines 99, 116
- **Finding:** These public methods have zero callers in the entire codebase (excluding `#[cfg(test)]`).
- **Recommendation:** Either add callers or remove (or mark `#[allow(dead_code)]` if intended for future use).

### 🟡 MEDIUM: `pub mod recode` exposed but unreachable
- **File:** `rail-core/src/lib.rs` line 60
- **Finding:** The entire recode module is publicly exported but nothing outside `src/recode/` imports from it.
- **Recommendation:** Either wire into CLI or gate behind `#[cfg(feature = "recode")]`.

### ℹ️ INFO: Zero `unsafe` blocks in recode
### ℹ️ INFO: Zero `todo!()` calls in recode
### ℹ️ INFO: Naming conventions consistent with rail-core
### ℹ️ INFO: Good `#[must_use]` coverage in ctx/namespace/id_vec

---

## Research Findings Applied

- **Duplicate const_fold confirmed** — standalone version is dead code, pass version is wired in
- **specialize pass confirmed functional** — TODO comments are outdated, all 6 listed items are implemented
- **Pipeline entry point confirmed missing** — no orchestrator equivalent to `Session::compile()`
- **Parser `if`/`else` gap confirmed** — entire feature dead at parsing stage
- **Name resolution gaps confirmed** — no actor/state namespace, no circular import detection
- **Type checker return type gap confirmed** — `ReturnTypeMismatch` never raised
- **Diagnostics bridge confirmed broken** — no `From` impls, no `Display` impls
- **Call graph block bug discovered** — previously unknown, found during audit
- **DCC address loss discovered** — previously unknown, found during audit
- **const_fold BindRef panic discovered** — previously unknown, found during audit

## Lessons

1. Don't trust TODO comments as documentation of missing features — the specialize pass TODO was entirely outdated and actively misleading.
2. Dead code in compiler codebases is particularly dangerous — `recode/const_fold.rs` would fail to compile if re-enabled, and its existence confused maintainers.
3. Pipeline integration tests are the only way to discover cross-cutting bugs like the call graph block issue — individual component tests alone are insufficient.
4. Resolution error types that use freeform strings instead of structured enums prevent tooling from handling errors programmatically.

## What Changed
[No code changes — Phase A was read-only verification. Changes will be made in a subsequent iteration after user discussion.]

## Suggested Next Actions

1. **Critical priority:** Fix const_fold `ctx.env[bind]` panic (passes/const_fold.rs:111)
2. **Critical priority:** Add `From<CompileError>` for `Diagnostic` + Display impls
3. **Critical priority:** Add `if`/`else` parsing to expr.rs parser
4. **Critical priority:** Fix call graph `for_children_mut` block omission
5. **Critical priority:** Fix DCC address loss in Loco→Roster lowering
6. **Critical priority:** Add stdlib loading and RecodeSession ~120 line glue
7. **High priority:** Add actor/state namespace to Resolve
8. **High priority:** Add circular import detection
9. **High priority:** Fix const_fold dead code and misleading specialize TODO
10. **High priority:** Add proc return type checking

Full details in each workstream section above.

---

## Phase B/C Completion — Fixes Applied

After Phase A findings were reviewed and approved, 26 fixes were applied across the recode pipeline in a second iteration. See [COMPLETION.md](./COMPLETION.md) for the full report.

### Quick Summary

| Metric | Phase A | Phase B/C |
|--------|---------|-----------|
| Test count | 446 | 508 (+62) |
| Test failures | 0 | 0 |
| Build warnings | 31+ | 0 |
| `#[must_use]` on store | 4/15 | 13/15 |
| Dead code files | 1 (745 lines) | 0 |

### Deferred Items
The following Phase A criticals remain deferred by design scope and are tracked separately:
- **F-01:** `if`/`else` parsing
- **F-05:** Actor/state name resolution namespace
- **F-21:** CLI `--recode` flag integration
- **F-37:** `RecodeSession` orchestration entry point

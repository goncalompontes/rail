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
Write the audit report at `/home/pontes/rail/.planning/phases/phase-7/AUDIT.md` with the following content:

```markdown
# Architecture Audit Report — Phase 7

**Date:** 2026-06-24
**Scope:** Full compiler pipeline audit across 13 module groups

## Summary

| Severity | Count |
|----------|-------|
| HIGH | 6 |
| MEDIUM | 16 |
| LOW | 12 |
| INFO | 15 |

## HIGH Findings

### H1 — Dummy spans on all type errors (type_check.rs)
Type errors use `SimpleSpan::new((), 0..0)` instead of real source locations. Every type error has position "0..0". AST nodes carry real spans but the type checker doesn't thread them into errors. Fix requires adding span to each TypeError variant or populating the existing span field on TypeError. Effort: large.

### H2 — MirLower panics on invariants (mir.rs:329, 387)
`lower_expr` calls `expect()` and `panic!()` on unresolved paths and indirect calls. While both are type-checker invariants, a compiler must not crash on internal bugs. Should return `Result<MirProgram, LowerError>`. Effort: medium.

### H3 — railc has no main.rs (railc/)
The CLI crate is a library crate with a placeholder `add` function. No binary entry point exists. Can't invoke the compiler from the command line. Effort: small (stub) to medium (full CLI).

### H4 — Workspace resolver v1 vs v3 (root Cargo.toml)
Edition 2024 implies resolver v3, but workspace has no explicit resolver setting, defaulting to v1. Causes build warning and potentially incorrect feature unification. Fix: add `resolver = "3"`. Effort: trivial.

### H5 — If-expressions not parsed (parser/expr.rs)
`ExprKind::If` is defined in AST, handled by resolution, type_check, pretty, and MIR lowering — but completely absent from the parser. 4 tests are #[ignore]d. Any source containing `if` fails to parse. Effort: medium.

### H6 — String + float literals not parsed (lexer.rs + parser/)
`Literal::String` is lexed but not parsed. `Literal::Float` is neither lexed nor parsed. 2 tests are #[ignore]d. Effort: small.

## MEDIUM Findings

### M1 — Thread-safe interner unnecessary (interner.rs)
`LazyLock<ThreadedRodeo>` uses Arc/RwLock internally. Compiler is single-threaded. A plain `Rodeo` would avoid atomic overhead. Effort: small.

### M2 — Generic span S is YAGNI (ast.rs)
Every AST type is generic over `S = SimpleSpan`. No downstream code ever instantiates with a different span type. Adds complexity to 25+ type definitions and every parser function signature. Effort: medium (remove S parameter).

### M3 — ImportDecl span inconsistency (ast.rs)
`ImportDecl::Wildcard` has a `span` field, `ImportDecl::Selected` doesn't. Error reporting for selected imports has no location. Effort: small.

### M4 — ActorDef missing NodeId (ast.rs)
Every definition type has a `NodeId` except `ActorDef`. Prevents referencing the actor definition in side tables. Effort: small.

### M5 — Constructor pattern inconsistency (ast.rs)
Some constructors accept `arena: &Bump` and return `&'bump Self`, others return `Self` by value. Callers must know which pattern each constructor uses. Effort: small.

### M6 — No error recovery in parser (parser/)
Parser fails on the first error and reports all remaining input as "unexpected." No `labelled()` calls for contextual error messages. Effort: medium.

### M7 — Recursive module loading depth (resolution.rs)
`load_module_recursive` has no depth limit. No path canonicalization. A deeply nested import chain could cause stack overflow. Effort: medium.

### M8 — find_proc O(N) linear scan (type_check.rs)
Called for every function call. Linearly scans ALL modules and items to find a ProcDef by NodeId. Should use a precomputed HashMap. Effort: small.

### M9 — First-error-only return (session.rs)
Session::compile returns only the first error from each phase. Users must fix-and-recompile to see the next error. The type checker already collects ALL errors. Effort: medium.

### M10 — Value::Const drops type info (mir.rs)
`Value::Const(Literal)` carries no Ty. MirVerify returns None for Const operands, skipping verification. A buggy lowering pass could emit invalid ops on constants without detection. Effort: medium.

### M11 — Return doesn't name return value (mir.rs)
`Terminator::Return` has no TempId. MirVerify can't check that the returned value matches the declared return type. Effort: medium.

### M12 — verify() returns Vec<String> (mir.rs)
String-based errors can't be matched or associated with source locations. Should follow the type checker's structured error pattern. Effort: medium.

### M13 — Unused deps: ariadne, indexmap, itertools (rail-core/Cargo.toml)
Three direct dependencies are completely unused in source code. Increase compile time and audit surface. Effort: trivial.

### M14 — No round-trip tests (pretty.rs)
Pretty-printer has 24 tests for output formatting, but zero tests that verify parse→pretty→parse round-trips. Output could diverge from parser without detection. Effort: small.

### M15 — No property-based testing (all)
No proptest for parser, type-checker, or pretty-printer. Random inputs may expose panics or inconsistencies. Effort: medium.

### M16 — missing Composite in HIR (hir.rs)
HirItem has ProcDef, Startup, and Binding but no Composite variant. Composite definitions are dropped during HIR lowering. HIR is incomplete for backends needing composite layout. Effort: small.

## LOW Findings

### L1 — buffer unused param in load_module_recursive (resolution.rs:230)
Parameter is passed unchanged through recursion but never written to. parse_file manages its own buffer. Clippy `only_used_in_recursion`. Effort: small.

### L2 — borrow_deref_ref (resolution.rs:570)
`match &*expr.kind` should be `match expr.kind`. Clippy lint. Effort: trivial.

### L3 — collapsible_if x4 (type_check.rs:128, 1063, 1091, 1108)
Nested ifs that can be collapsed with let-chains. Clippy lint. Effort: small.

### L4 — collapsible_if x4 (mir.rs:627, 634, 647, 699)
Same pattern in MirVerify. Effort: small.

### L5 — check_expr dead code (type_check.rs:969)
`#[allow(dead_code)]` method never called. Effort: small.

### L6 — explicit_auto_deref (mir.rs:451)
Redundant `*` deref on Ty. Clippy lint. Effort: trivial.

### L7 — new_without_default x6 (6 files)
Clippy wants Default impls for: MirLower, MirVerify, NodeIdGen, PrettyCtx, Resolver, Session. Effort: trivial.

### L8 — let_and_return (parser/import.rs:38)
Unnecessary let binding before return. Clippy lint. Effort: trivial.

### L9 — only_used_in_recursion (resolution.rs:230)
Same as L1. Clippy lint. Effort: trivial.

### L10 — too_many_arguments (ast.rs:405)
ProcDef::new with 8 args exceeds default limit of 7. Clippy lint. Effort: small (add allow or box params).

### L11 — Missing Debug on HirProgram, HirItem (hir.rs)
Can't println! or assert on these types. Hinders debugging. Effort: trivial.

### L12 — Empty unit.rs (unit.rs)
Reserved module with no content. Either add a comment or remove. Effort: trivial.

## INFO Findings

### I1 — No namespace type safety on Spur (interner.rs)
Spur is a plain u32. No distinction between value-name, type-name, and state-name Spurs. Risk of accidental cross-namespace lookup. Effort: medium.

### I2 — unresolved doc links (parser/mod.rs, type_check.rs)
Two intra-doc links to removed/moved items. Effort: trivial.

### I3 — Dead MapExtra alias (parser/mod.rs)
Type alias defined but never used in any parser file. Effort: trivial.

### I4 — duplicate true/false literal parsers (parser/expr.rs)
Two nearly identical parser functions for Bool literals. Effort: small.

### I5 — unused Span type alias (lexer.rs)
`pub type Span = Range<usize>` is defined but never used. The lexer uses SimpleSpan. Effort: trivial.

### I6 — No reachability checking in MirVerify (mir.rs)
BFS from entry_block not performed. Dead blocks are not reported. Effort: small.

### I7 — `_cfg` misleading prefix (mir.rs:607)
Parameter used extensively but prefixed with underscore suggesting unused. Effort: trivial.

### I8 — Comparison ops return None from get_type_of_op (mir.rs)
Branch condition checks are skipped for comparison results. Effort: small.

### I9 — No integration tests (all)
All 179 tests are unit tests inside source files. No tests/ directory. Effort: small.

### I10 — No benchmarks (all)
No criterion or benchmark targets. Effort: medium (when needed).

### I11 — lasso multi-threaded feature (Cargo.toml)
ThreadedRodeo for single-threaded compiler. Not incorrect, just unnecessary overhead. Effort: trivial.

### I12 — chumsky either + direct either dep (Cargo.toml)
Two dependency paths to the same crate. Effort: trivial.

### I13 — arena leak in tests (type_check.rs)
Box::leak(Box::new(Bump::new())) in test helpers. Works but leaks per test call. Effort: medium.

### I14 — decl_types.clone() per proc body (type_check.rs)
HashMap cloned for each proc. Small programs fine, but O(procs × decls) for large ones. Effort: medium.

### I15 — Ty pointer-equality optimization available (type_check.rs)
Types are hash-consed so std::ptr::eq gives O(1) comparison vs O(depth) PartialEq. Effort: small.

## Top Recommendations for Implementation

1. **Fix workspace resolver** (H4) — 1 line, removes build warning
2. **Fix clippy warnings** (L1-L10) — mechanical, 19 errors to 0
3. **Remove unused deps** (M13) — ariadne, indexmap, itertools
4. **Add Debug derives** (L11) — HirProgram, HirItem
5. **Fix MirLower panics** (H2) — return Result instead of panic
6. **Fix Return(TempId)** (M11) — enables return type verification
7. **Add type to Value::Const** (M10) — enables constant type checking

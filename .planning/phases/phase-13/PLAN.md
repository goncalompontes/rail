# Plan: Full codebase refactor

**Phase:** 13
**Created:** 2026-06-26T20:10:00Z
**Status:** confirmed

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | Scope | Waves 1-9 apply all 7 priority areas per module |
| D-02 | Priority Order | 9 waves ordered highest-complexity-first |
| D-03 | Acceptance Criteria | 7 gates applied after each wave |
| D-04 | Out of Scope | Boundaries documented in Constraints section |
| D-05 | Risks | Mitigations embedded in task execution order |

## Execution Strategy

- Module-by-module: each wave completes all 7 priority areas for one module before moving on
- Incremental: compile and test after each function extraction step
- Commit after each verified wave
- Highest-complexity-first: type_check.rs first (biggest win, highest risk)

## Waves

### Wave 1: semantic/type_check.rs (1968 lines)

**Target:** type_check.rs → split into submodules under semantic/
**Trace:** D-01 (decomposition), D-02 (highest complexity first)

1.1 Audit: Identify cohesive function groups (TypeChecker struct, unification, TyKind construction, tests)
1.2 Extract TypeChecker struct + methods → `semantic/checker.rs` — verify: cargo build && cargo test
1.3 Extract unification logic → `semantic/unify.rs` — verify: cargo build && cargo test
1.4 Extract TyKind/type construction → `semantic/type_builder.rs` — verify: cargo build && cargo test
1.5 Apply naming improvements in extracted files — verify: cargo build
1.6 Apply code deduplication — extract repeated patterns — verify: cargo build && cargo test
1.7 Centralize TypeCheckError variants if scattered — verify: cargo build
1.8 Public API audit + rustdoc on new pub items — verify: cargo build && cargo test
1.9 Verify wave acceptance criteria (all 7 gates) — verify: cargo build && cargo test && cargo clippy
1.10 Commit: `refactor(semantic): split type_check.rs into checker, unify, type_builder submodules`

### Wave 2: semantic/resolution.rs (957 lines)

**Target:** resolution.rs → split into submodules under semantic/
**Trace:** D-02 (adjacent to type_check — do immediately after)

2.1 Audit: Identify cohesive groups (scopes, import resolution, module loading, tests)
2.2 Extract rib stack / scope management → `semantic/scope.rs` — verify: cargo build && cargo test
2.3 Extract import resolution → `semantic/import_resolver.rs` — verify: cargo build && cargo test
2.4 Extract module loading → `semantic/module_loader.rs` — verify: cargo build && cargo test
2.5 Rename ambiguous identifiers — verify: cargo build
2.6 Consolidate duplicated scope traversal patterns — verify: cargo build && cargo test
2.7 Centralize ResolutionError variants — verify: cargo build
2.8 Public API audit + rustdoc — verify: cargo build && cargo test
2.9 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
2.10 Commit: `refactor(semantic): split resolution.rs into scope, import_resolver, module_loader`

### Wave 3: optimizer/mir.rs (1535 lines)

**Target:** separate MIR types from lowering logic
**Trace:** D-02 (self-contained module)

3.1 Audit: Separate MIR type defs (Cfg, BasicBlock, Instruction, Terminator, Value, TempId) from lowering
3.2 Extract MIR type definitions → `optimizer/types.rs` — verify: cargo build && cargo test
3.3 Rename remaining mir.rs to focus on lowering — verify: cargo build
3.4 Apply naming cleanup in MIR types and lowering — verify: cargo build
3.5 Consolidate duplicate instruction construction patterns — verify: cargo build && cargo test
3.6 Error type consolidation — verify: cargo build
3.7 Public API audit + rustdoc — verify: cargo build && cargo test
3.8 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
3.9 Commit: `refactor(optimizer): split MIR types from lowering into types.rs`

### Wave 4: optimizer/passes/ (fold.rs 1203 + 4 other files)

**Target:** fold.rs, mod.rs, cfg.rs, dce.rs, ip.rs
**Trace:** D-05 (dead code check)

4.1 Check fold.rs for dead code — run clippy dead_code lint (flag for user, do NOT remove silently)
4.2 Audit fold.rs: separate fold/visit trait infra from operations
4.3 Extract visit traits → `optimizer/visit.rs` — verify: cargo build && cargo test
4.4 Apply naming and deduplication across passes/ — verify: cargo build && cargo test
4.5 Consolidate common pass iteration patterns — verify: cargo build && cargo test
4.6 Public API audit + rustdoc — verify: cargo build && cargo test
4.7 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
4.8 Commit: `refactor(optimizer): split passes/ — extract visit traits, clean up fold.rs`

### Wave 5: pretty.rs (1360 lines)

**Target:** pretty.rs → split into pretty/ module
**Trace:** D-02 (low risk, pure formatting)

5.1 Audit: split by AST node category (expressions, statements, procedures, composites, imports)
5.2 Extract expression formatting → `pretty/expr.rs` — verify: cargo build && cargo test
5.3 Extract statement formatting → `pretty/stmt.rs` — verify: cargo build && cargo test
5.4 Extract procedure/composite formatting → `pretty/decl.rs` — verify: cargo build && cargo test
5.5 Keep program dispatch + shared helpers → `pretty/mod.rs` — verify: cargo build && cargo test
5.6 Apply naming + deduplication — verify: cargo build && cargo test
5.7 Public API audit + rustdoc — verify: cargo build && cargo test
5.8 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
5.9 Commit: `refactor: split pretty.rs into pretty/ module by AST category`

### Wave 6: parser/ (10 files, ~1582 lines)

**Target:** parser/mod.rs, actor.rs, binding.rs, composite.rs, expr.rs, import.rs, proc.rs, program.rs, startup.rs, stmt.rs, types.rs
**Trace:** D-02 (already well-structured)

6.1 Apply naming review across parser/ files — verify: cargo build
6.2 Deduplicate common combinator patterns → parser/util.rs — verify: cargo build && cargo test
6.3 Consolidate free-standing parser functions — verify: cargo build && cargo test
6.4 Public API audit + rustdoc — verify: cargo build && cargo test
6.5 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
6.6 Commit: `refactor(parser): naming cleanup, deduplicate combinator patterns, add util.rs`

### Wave 7: ast.rs (660 lines)

**Target:** ast.rs
**Trace:** D-02 (foundational but stable)

7.1 Review AST type definitions for naming clarity — verify: cargo build
7.2 Extract Display/Debug impls if >100 lines — otherwise skip — verify: cargo build && cargo test
7.3 Consolidate duplicated type annotation patterns — verify: cargo build && cargo test
7.4 Public API audit + rustdoc — verify: cargo build && cargo test
7.5 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
7.6 Commit: `refactor(ast): naming cleanup, optional Debug/Display extraction`

### Wave 8: lexer.rs (408 lines)

**Target:** lexer.rs
**Trace:** D-02 (relatively clean)

8.1 Apply naming improvements to Token variants and lexer functions — verify: cargo build
8.2 Consolidate related token pattern helpers — verify: cargo build && cargo test
8.3 Public API audit + rustdoc — verify: cargo build && cargo test
8.4 Verify wave acceptance criteria (7 gates) — verify: cargo build && cargo test && cargo clippy
8.5 Commit: `refactor(lexer): naming cleanup, pattern consolidation`

### Wave 9: interner.rs + lib.rs + unit.rs (small files)

**Target:** interner.rs (12 lines), lib.rs, unit.rs (8 lines)
**Trace:** D-02 (quick wins)

9.1 Review lib.rs module declarations — add doc comments — verify: cargo build
9.2 Review interner.rs naming — verify: cargo build && cargo test
9.3 Public API audit + rustdoc for all 3 files — verify: cargo build && cargo test
9.4 Verify wave acceptance criteria (7 gates) — full cargo test && cargo clippy
9.5 Commit: `refactor: final cleanup — lib.rs docs, interner naming, unit tidy`

## Constraints (from D-04)

- No behavior changes
- No architecture redesign of pipeline stages
- No new features
- No dependency changes in Cargo.toml
- No module renaming in lib.rs (internal submodule rearrangement OK)
- No test restructuring (inline tests stay inline; move WITH extracted functions)
- No railc CLI changes
- Perf improvements accepted as bonus side effect

## Risk Mitigations (from D-05)

| Risk | Mitigation |
|------|-----------|
| type_check.rs splitting breaks compile | Extract one group at a time, compile after each extraction |
| Inline tests break when functions move | Move test blocks alongside extracted functions |
| Naming changes cause cascade failures | Rename first, compile across entire crate, then restructure |
| Merge conflicts from interrupted work | Commit after each verified wave |
| Dead code in fold.rs | Run clippy dead_code lint, flag for user decision |

## Verification (7 gates from D-03)

After each wave, verify:
1. `cargo build` — zero warnings
2. `cargo test` — all 252+ tests passing
3. `cargo clippy --all-targets -- -D warnings` — zero warnings
4. `cargo build --release` — zero warnings
5. No file exceeds 800 lines (target 200-400)
6. No new pub items added (helpers stay pub(crate) or private)
7. Rustdoc on all new pub items

# Testing

## Framework

- **Standard `#[test]` attribute** — no external test frameworks (e.g. no `rstest`, `proptest`, `quickcheck`)
- **No integration test directory** — no `tests/` in any crate
- **No doctests** — doc comments (`///`) do not contain code examples
- **No coverage tool** configured (e.g. no `tarpaulin`, `kcov`, `llvm-cov` in config)

## Toolchain

- Rust **nightly** (per `.mise.toml`)
- Tests run via `cargo test` (no nextest, no custom test runner)

## Organization

All tests are **unit tests co-located in source files** under:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    // ...
}
```

Every `#[test]` function lives directly in `tests` module within its source file.

## Test Count

**106 passing tests** across 6 files in 2 crates:

| File | Tests | What it tests |
|------|-------|---------------|
| `rail-core/src/lexer.rs` | 18 | Lexer: tokenization correctness |
| `rail-core/src/parser/program.rs` | 34 | Full program parser |
| `rail-core/src/parser/stmt.rs` | 14 | Statement/block parser |
| `rail-core/src/pretty.rs` | 31 | AST pretty-printing (`Display`) |
| `rail-core/src/semantic/resolution.rs` | 8 | Name resolution |
| `railc/src/lib.rs` | 1 | Placeholder (`it_works`) |

## Test Patterns

### 1. Lexer tests (`lexer.rs:200-406`)

Helper function to collect tokens, then `assert_eq!` against expected token vectors:

```rust
fn collect(source: &str) -> Vec<Token<'_>> {
    lex(source).map(|(tok, _)| tok).collect()
}

#[test]
fn test_keywords() {
    let tokens = collect("actor automation composite ...");
    assert_eq!(tokens, vec![Token::Actor, Token::Automation, ...]);
}
```

Pattern: **input → expected output** table-driven style, one assertion per test.

### 2. Parser tests — program-level (`program.rs:77-312`)

Helpers `parse_ok()` and `parse_err()` wrap the full lex+parse pipeline:

```rust
fn parse_ok(source: &str) {
    let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
    let result = program_parser()
        .parse_with_state(tokens.as_slice(), &mut state)
        .into_result();
    assert!(result.is_ok(), "parse failed for {source:?}: {:?}", result);
}

fn parse_err(source: &str) {
    // ... same pipeline but assert!(result.is_err()) ...
}
```

All tests follow a one-liner pattern: `parse_ok("syntax")` or `parse_err("bad syntax")`.

### 3. Parser tests — statement/block level (`stmt.rs:75-240`)

Helper `parse_block_ok()` receives a closure to inspect the AST:

```rust
fn parse_block_ok(source: &str, f: impl FnOnce(&Block<'_>, &Bump)) {
    // lex → parse → unwrap → call f(block, &arena)
}

#[test]
fn single_expr_stmt() {
    parse_block_ok("{ 42; }", |block, _| {
        assert_eq!(block.stmts.len(), 1);
        assert!(matches!(...));
    });
}
```

### 4. Pretty-printer tests (`pretty.rs:534-1006`)

Extensive use of helper builders (`s()`, `nid()`, `ident()`, `path_from()`, `block()`, `expr()`, `es()`, `program()`) to construct ASTs programmatically, then assert on `Ast(prog).to_string()`:

```rust
fn s() -> SimpleSpan { (0..0).into() }
fn nid() -> NodeId { NodeId(0) }
fn ident(name: &str) -> Ident<SimpleSpan> { ... }

#[test]
fn import_wildcard() {
    let arena = Bump::new();
    let import = ImportDecl::Wildcard { ... };
    let prog = program(&arena, &[ProgramItem::Import(&import)]);
    assert_eq!(Ast(prog).to_string(), "import foo::bar::*");
}
```

Since the AST uses `bumpalo` arena allocation, tests construct ASTs manually inside a `Bump::new()` scope.

### 5. Name resolution tests (`resolution.rs:705-825`)

Helper `resolve_source()` returns resolutions + errors:

```rust
fn resolve_source(source: &str) -> (HashMap<NodeId, ResolvedDef>, Vec<ResolutionError>) {
    // parse → resolve → return
}

#[test]
fn resolve_proc_call() {
    let (resolutions, errors) = resolve_source("proc foo() { } proc bar() { foo(); }");
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    assert!(resolutions.len() >= 1, ...);
}
```

## Areas Tested

| Module | File | Tests | Coverage Notes |
|--------|------|-------|----------------|
| Lexer | `lexer.rs` | 18 keywords, punctuation, literals, identifiers, comments, whitespace, errors, spans, display, edge cases | Good — covers all token types, error paths, and boundary conditions |
| Parser — full program | `parser/program.rs` | 34 imports, procs, composites, actors, bindings, startup, full programs, error cases | Good coverage of valid/invalid syntax; uses `parse_ok`/`parse_err` helpers |
| Parser — statements | `parser/stmt.rs` | 14 empty block, expr stmts, let bindings, nested blocks, binary ops, error cases | Covers block structure; uses AST inspection via closures |
| Pretty-printer | `pretty.rs` | 31 all AST node types rendered to string | High coverage — every AST variant is round-tripped through Display |
| Name resolution | `semantic/resolution.rs` | 8 binding resolution, proc calls, unresolved names, params, shadowing, missing import | Basic coverage; only covers single-file resolution |
| CLI placeholder | `railc/src/lib.rs` | 1 `add(2, 2) == 4` | Placeholder test from `cargo new` template |

## Areas Not Tested

| Module | File | Notes |
|--------|------|-------|
| AST definitions | `ast.rs` | No unit tests (tested indirectly via pretty-printer and parser tests) |
| String interning | `interner.rs` | No direct tests |
| Compilation unit | `unit.rs` | No tests |
| Parser — binding | `parser/binding.rs` | No direct tests (covered indirectly via program-level parser tests) |
| Parser — composite | `parser/composite.rs` | No direct tests |
| Parser — expression | `parser/expr.rs` | No direct tests |
| Parser — import | `parser/import.rs` | No direct tests |
| Parser — proc | `parser/proc.rs` | No direct tests |
| Parser — startup | `parser/startup.rs` | No direct tests |
| Parser — type | `parser/types.rs` | No direct tests |
| Parser — actor | `parser/actor.rs` | No direct tests |
| Parser — module root | `parser/mod.rs` | No direct tests |
| Semantic — module | `semantic/mod.rs` | No tests |
| Semantic — session | `semantic/session.rs` | No tests |
| rail-core lib | `lib.rs` | No tests |
| railc CLI entry | `main.rs` | Does not exist yet (CLI is `lib.rs` only) |

## CI

- **No CI/CD configuration** found in the repository (no `.github/` directory, no `.gitlab-ci.yml`, etc.)
- Tests must be run manually via `cargo test`

## Gaps & Observations

1. **Integration tests absent** — there is no `tests/` directory in any crate. No end-to-end test exercises the full pipeline (lex → parse → resolve → codegen).
2. **Parser sub-modules untested in isolation** — `parser/expr.rs`, `parser/binding.rs`, etc. have no dedicated `#[cfg(test)]` blocks. The higher-level `program.rs` and `stmt.rs` tests cover them indirectly.
3. **Semantic analysis coverage is thin** — only `resolution.rs` has tests (8 tests, single-file only). `session.rs` has no tests.
4. **No property-based or fuzz testing** — no `proptest`, `quickcheck`, or `cargo-fuzz` usage.
5. **No doctests** — none of the public API has doc-comment examples.
6. **No coverage tracking** — no coverage tool configured, no coverage thresholds enforced.

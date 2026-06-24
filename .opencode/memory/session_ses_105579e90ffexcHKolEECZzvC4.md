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
Audit the peripheral modules of the rail compiler at /home/pontes/rail for architecture and code quality.

Thoroughness: very thorough

## Modules to audit

### 1. rail-core/src/pretty.rs (1000+ lines)
- AST pretty printer with DisplayWith trait

**Audit for:**
- DisplayWith trait vs implementing std::fmt::Display — right choice?
- PrettyCtx indentation — simple counter, any issues with nested structures?
- Dead code from AST types that are never pretty-printed?
- Clippy `new_without_default` warning
- Test coverage: are there round-trip tests (parse → pretty → parse)?

### 2. railc/ — CLI binary crate
- Current stub with placeholder `add` function

**Audit for:**
- Binary entry point — missing main.rs?
- CLI framework choice (clap? argh? custom?)
- Should it use anyhow for error handling?
- Architecture: thin CLI wrapper around rail-core?
- Testing: integration tests for CLI?

### 3. Cargo.toml (workspace root + rail-core + railc)
**Audit for:**
- Workspace resolver (v1 vs v3 for edition 2024)
- Dependency selection: is each crate pulling its weight?
- Unused dependencies?
- Dev-dependencies? Benchmark dependencies?
- Feature flags? (lasso multi-threaded — needed for single-threaded compiler?)

### 4. rail-core/src/unit.rs
- Empty placeholder file

**Audit for:**
- Should this be removed or is it reserved for future use?

### 5. Test infrastructure
- All 172 tests are inside source files (no tests/ directory)

**Audit for:**
- Should we have integration tests?
- Property-based testing (proptest) for parser/type-checker?
- Fuzz testing for the compiler pipeline?
- Benchmark suite for compilation speed?

For each finding, return:
- Severity: HIGH / MEDIUM / LOW / INFO
- Category: data-structures / type-safety / invariants / best-practices / compiler-patterns / dead-code
- Description
- Recommendation
- Effort: small / medium / large

---

ASSISTANT:
I'll start by mapping the project structure and reading each file systematically. Let me begin with parallel exploration.
</conversation_update>

</existing_memory>

<conversation_update>
ASSISTANT:
Now I have a comprehensive picture. Here is the full audit:

---

## Audit Report: rail Compiler Peripheral Modules

### 1. `rail-core/src/pretty.rs` (1006 lines)

#### 1.1 DisplayWith trait vs `std::fmt::Display` — right choice?
**Severity:** INFO · **Category:** best-practices

The `DisplayWith` trait is appropriate here. The AST types are generic over span type `S` and lifetime `'bump`, so they can't implement `std::fmt::Display` directly (no `Display` bound on `S`). The `Ast` newtype wrapper provides `fmt::Display` as the public entry point. This matches the rustc pattern (e.g., `ty::Ty` vs `ty::print::PrettyPrinter`).

One minor concern: `DisplayWith` duplicates most of `fmt::Display`'s signature but adds `ctx: &mut Self::Ctx` — that's exactly its value proposition (threading the indentation context). No issue here.

#### 1.2 PrettyCtx indentation — correctness for nested structures
**Severity:** INFO · **Category:** data-structures

The `PrettyCtx` uses a simple `usize` counter incremented/decremented in `nest()`. This is correct for all current usage. The `nest` method is a closure-based RAII pattern: increment on entry, decrement on exit via `drop`. It handles nested blocks, composites, transitions, and states correctly.

However, the `write_indent()` method uses a for-loop that writes `self.indent * self.indent_size` spaces character-by-character. For deeply nested code (say 100 levels deep at 4 spaces = 400 spaces), this is 400 `write_str(" ")` calls. This is fine for a compiler pretty-printer (not hot code) but could be optimized with `write_str(&" ".repeat(n))`.

**Recommendation:** OPTIONAL — use `format!` or `" ".repeat()` for indentation. Effort: trivial.

#### 1.3 Dead code from AST types never pretty-printed
**Severity:** LOW · **Category:** dead-code

All AST types are covered by their `DisplayWith` impls. Cross-checking `ast.rs` exports against `pretty.rs`:

| AST type | pretty impl | Status |
|----------|------------|--------|
| `Ident` | Line 112 | OK |
| `PathIdent` | Line 120 | OK |
| `Type` | Line 134 | OK |
| `Expr` / `ExprKind` | Line 142 | OK — all 10 variants covered |
| `Block` | Line 207 | OK |
| `Stmt` | Line 227 | OK — all 3 variants |
| `ImportDecl` | Line 244 | OK — both variants |
| `Param` | Line 270 | OK |
| `ProcDef` | Line 280 | OK |
| `CompositeDef` | Line 306 | OK |
| `CompositeField` | Line 335 | OK |
| `CompositeItem` | Line 345 | OK — both variants |
| `ActorDef` | Line 356 | OK |
| `ActorState` | Line 376 | OK |
| `ActorTransition` | Line 398 | OK |
| `BindingDecl` | Line 417 | OK |
| `BindingKind` | Line 428 | OK — both variants |
| `InitExpr` | Line 442 | OK |
| `InitKind` | Line 452 | OK — both variants |
| `FieldInit` | Line 482 | OK |
| `FieldValue` | Line 492 | OK — both variants |
| `ProgramItem` | Line 503 | OK — all 5 variants |
| `Program` | Line 520 | OK |

**No dead code found.** All AST constructs are pretty-printed.

#### 1.4 Clippy `new_without_default` warning
**Severity:** LOW · **Category:** best-practices

Line 23: `PrettyCtx::new()` triggers clippy `new_without_default`. This is one of 5 instances across the codebase:

| Location | Type |
|----------|------|
| `pretty.rs:23` | `PrettyCtx` |
| `parser/mod.rs:71` | `NodeIdGen` |
| `semantic/resolution.rs:164` | `Resolver` |
| `semantic/session.rs:68` | `Session` |
| `optimizer/mir.rs:146` | `MirLower` |
| `optimizer/mir.rs:566` | `MirVerify` |

**Recommendation:** Add `impl Default` delegating to `new()` for `PrettyCtx`. Effort: trivial (5 lines). Fix all 6 instances while you're at it.

#### 1.5 Test coverage — round-trip tests?
**Severity:** MEDIUM · **Category:** invariants

There are 24 tests in `#[cfg(test)] mod tests` at the bottom of pretty.rs. They all test **pretty-printing** of hand-constructed AST nodes. They do NOT test **round-trip** (parse → pretty → parse). There are zero round-trip tests anywhere in the codebase.

Without round-trip tests, the pretty-printer could diverge from the parser's output format without detection. For example, whitespace differences, operator precedence not matching, or keywords out of sync.

**Recommendation:** Add 2-3 round-trip tests using the existing test infrastructure. Parse a Rail source string → pretty-print → re-parse → compare ASTs. Focus on tricky cases like operator precedence, nested blocks, and string escaping. Effort: small.

#### 1.6 Clippy `clone_on_copy` warning in test code
**Severity:** INFO · **Category:** best-practices

Line 844: `item.clone()` where `item: Expr<'_, SimpleSpan>` implements `Copy`. This is because `Expr` derives `Copy`, but the test code calls `.clone()` anyway.

**Recommendation:** Remove `.clone()` call. Effort: trivial.

#### 1.7 Unused `std::f64` import
**Severity:** INFO · **Category:** dead-code

Line 536: `use std::f64;` is imported but only `f64::consts::PI` is used at line 999. The import could be `use std::f64::consts;` instead, or inline the constant.

**Recommendation:** Narrow the import or remove it (only one usage). Effort: trivial.

---

### 2. `railc/` — CLI Binary Crate

#### 2.1 No `main.rs` — missing binary entry point
**Severity:** HIGH · **Category:** dead-code

The `railc` crate has only `src/lib.rs` and **no `src/main.rs`**. It is currently a library crate, not a binary. The `Cargo.toml` has no `[[bin]]` section and `cargo build -p railc` produces a `.rlib`, not an executable.

The `lib.rs` is a `cargo new` placeholder containing `pub fn add(left: u64, right: u64) -> u64 { left + right }` with a trivial test.

**Recommendation:** Either:
- **If railc is meant to be the CLI now:** Create `railc/src/main.rs` that calls into `rail-core`. Add `clap` or `argh` for CLI argument parsing.
- **If railc is deferred:** Move it to a `bin/` directory or add a `#![allow(dead_code)]` and mark this clearly.

Effort: small to create the stub, or inform the user about the current state.

#### 2.2 CLI framework choice
**Severity:** MEDIUM · **Category:** compiler-patterns

Currently no CLI framework. For a compiler CLI, standard choices are:
- **clap** (de facto standard, 32k+ GitHub stars, derive API, good for complex CLIs)
- **argh** (simpler, smaller compile times, good for simple CLIs)

**Recommendation:** Use `clap` with the derive feature. It's the standard for Rust CLIs and will support subcommands (`build`, `check`, `format`, etc.) as the compiler grows. If compile times are a concern, gate `clap` behind a feature flag or use `argh`. Effort: small.

#### 2.3 Error handling — anyhow?
**Severity:** MEDIUM · **Category:** best-practices

The binary crate should use `anyhow` for top-level error handling. `rail-core` correctly uses `thiserror` for structured library errors; `railc` should wrap these with `anyhow::Context` for human-readable CLI output.

**Recommendation:** Add `anyhow` to `railc/Cargo.toml` dependencies. The `main` function should return `anyhow::Result<()>`. Effort: small.

#### 2.4 Architecture: thin CLI wrapper
**Severity:** INFO · **Category:** compiler-patterns

The architecture intent (thin CLI wrapper around `rail-core`) is correct. `rail-core` should remain framework-free; `railc` is where `clap`, `anyhow`, and I/O live. Currently `railc` depends on nothing (`[dependencies]` is empty in `railc/Cargo.toml`), confirming it's a stub.

**Recommendation:** When implementing, `railc` should depend on `rail-core` and `anyhow` (and optionally `clap`). No business logic in railc. Effort: N/A (design note).

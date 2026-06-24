# Concerns, Risks, and Technical Debt

Last updated: 2026-06-24

## Severity Key

| Severity | Meaning |
|----------|---------|
| **High** | Will cause problems in the near term — bugs, build breakage, blocked features |
| **Medium** | Should be addressed before a release — quality, maintainability, test gaps |
| **Low** | Nice to fix — style, minor ergonomics, deferred features |

---

## 1. Missing Infrastructure & Configuration

### 1.1 No `.gitignore`
**Severity: Medium**  
**File:** root  
Generated artifacts (`target/`, `.DS_Store`, editor temp files) are not git-ignored. Risk of accidentally committing build artifacts.

### 1.2 No `rustfmt.toml` / `.rustfmt.toml`
**Severity: Low**  
**File:** root  
No project-level formatting configuration. Code uses default `rustfmt`. This is acceptable for early development but may cause formatting inconsistency as the team grows.

### 1.3 No `clippy.toml` / `.clippy.toml`
**Severity: Low**  
**File:** root  
No Clippy configuration. Lint suppressions (if any) would be inline `#[allow(...)]` — currently there are none.

### 1.4 No CI Configuration
**Severity: Medium**  
**File:** root  
No `.github/workflows/`, `.circleci/`, or `.gitlab-ci.yml`. No automated build, test, or lint checks run on push/PR. Risk of regressions reaching `main`.

### 1.5 No License File
**Severity: Low**  
**File:** root  
No `LICENSE`, `COPYING`, or `license` field in any `Cargo.toml`. The project's open-source / licensing status is unclear.

### 1.6 No `.editorconfig`
**Severity: Low**  
**File:** root  
No editor-agnostic formatting hints file.

---

## 2. Binary / CLI Structure

### 2.1 `railc` Is a Placeholder
**Severity: High**  
**File:** `/home/pontes/rail/railc/src/lib.rs` (lines 1–14)  
`railc/src/lib.rs` contains only a dummy `add` function and a trivial test. There is no `src/main.rs`, no CLI argument parsing, and no executable binary. The crate is currently unusable as a CLI tool.

### 2.2 `railc` Has No Dependencies
**Severity: Medium**  
**File:** `/home/pontes/rail/railc/Cargo.toml` (line 6)  
The `[dependencies]` section is empty. Once a CLI is implemented, it will need `clap` (or similar), error-reporting crates, `ariadne`, etc.

---

## 3. Dead / Empty Code

### 3.1 `unit.rs` Is Empty
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/unit.rs` (lines 1–2)  
The `unit` module is declared in `lib.rs` (`pub mod unit;`) but the file contains only blank lines. This is likely a placeholder for a codegen / EXRAIL unit emission module that was never started.

### 3.2 `ariadne` Dependency Is Unused
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/Cargo.toml` (line 10)  
`ariadne = "0.6.0"` is listed as a dependency but is never imported or used anywhere in the codebase. It was clearly intended for error diagnostics but was never wired up. Comment in `session.rs` confirms: "in the future this will carry ariadne `Report`s". Currently `CompileError` is a plain `String`.

### 3.3 `init_value` Parser in `binding.rs` Is Reachable?
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/src/parser/binding.rs` (lines 83–116)  
The `new Type { ... }` and `new Type(...)` initializer parsers are defined but may only be testable through full program parsing (no dedicated test module for binding parsing).

---

## 4. Panic / Unwrap / Expect in Production Code

### 4.1 `.expect()` in Resolution — Rib Stack
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/semantic/resolution.rs` (lines 364–365)  
```rust
let type_rib = self.type_ribs.last_mut().expect("no type rib");
let value_rib = self.value_ribs.last_mut().expect("no value rib");
```
These two `.expect()` calls will panic if the rib stack is empty. The `Resolver` enters a scope before calling these, so it should be safe under normal conditions, but a bug in scope entry ordering could cause a panic instead of a recoverable error.

### 4.2 `.unwrap()` in Test Helper
**Severity: Low** (test code only)  
**File:** `/home/pontes/rail/rail-core/src/semantic/resolution.rs` (line 726)  
```rust
let program = parser::program::program_parser()
    .parse_with_state(tokens.as_slice(), &mut state)
    .into_result()
    .unwrap();
```
The test helper `resolve_source` uses `.unwrap()` on a parse result. If parsing fails, the panic message will be opaque.

### 4.3 `panic!()` in Test Helper
**Severity: Low** (test code only)  
**File:** `/home/pontes/rail/rail-core/src/parser/stmt.rs` (lines 100, 156, 169, 199, 214)  
Multiple `panic!()` calls in test code:
- Line 100: `result.unwrap_or_else(|e| panic!("parse failed..."))`
- Lines 156, 169, 199, 214: pattern-match `panic!("expected ...")` when assertion fails

These are in `#[cfg(test)]` blocks so they don't affect production, but they make test failures harder to diagnose than using `assert!` / `assert_eq!` / `unreachable!`.

### 4.4 `panic!()` in Lexer Test
**Severity: Low** (test code only)  
**File:** `/home/pontes/rail/rail-core/src/lexer.rs` (line 403)  
```rust
panic!("expected Ident token");
```
Should use `assert!` or `assert_eq!` for clearer failure messages.

---

## 5. Error Handling Gaps

### 5.1 `CompileError` Is a String
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/semantic/session.rs` (lines 44–47)  
```rust
pub struct CompileError {
    pub message: String,
}
```
Error type lacks structured information (source spans, error codes, chained causes). The comment on lines 41–43 acknowledges this as deferred work: "in the future this will carry ariadne `Report`s with source spans".

### 5.2 Lexer Swallows Errors
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/src/lexer.rs` (line 131)  
```rust
.map(|(result, span)| (result.unwrap_or(Token::Error), span.into()))
```
Unrecognized characters are silently converted to `Token::Error` instead of propagating a detailed error. The parser must then handle `Token::Error` nodes, which may lead to confusing parse errors rather than clear lexer diagnostics.

### 5.3 No `ResolutionError` for Duplicate Definitions
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/semantic/resolution.rs`  
The `ResolutionErrorKind` enum does not include a `DuplicateDefinition` variant. If the same name is defined twice in the same scope, the second insertion will silently overwrite the first in the rib map (`HashMap<Spur, ResolvedDef>`).

---

## 6. Global State

### 6.1 Global Static Interner
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/interner.rs` (lines 1–12)  
```rust
static INTERNER: LazyLock<ThreadedRodeo<Spur>> = LazyLock::new(ThreadedRodeo::new);
```
The lasso `ThreadedRodeo` is a global static that is never freed. This means:
- Interned strings accumulate forever (not a problem for single-shot compilation, but problematic for an LSP server)
- No way to isolate interner state between independent compilation sessions
- Thread-safe but global: all concurrent compilations share the same interner

---

## 7. Test Coverage Gaps

### 7.1 No Integration Tests Directory
**Severity: Medium**  
**File:** `tests/` directory does not exist.  
All tests are unit tests inside source files (`#[cfg(test)] mod tests`). There are no integration tests that test the library as an external consumer would.

### 7.2 Parser Sub-Modules Lack Unit Tests
**Severity: Medium**  
| File | Test count (approx) | Concern |
|------|--------------------|---------|
| `parser/program.rs` | ~34 | Well tested |
| `parser/stmt.rs` | ~14 | Well tested |
| `parser/expr.rs` | 0 | No direct tests — tested indirectly through program tests |
| `parser/proc.rs` | 0 | No direct tests |
| `parser/composite.rs` | 0 | No direct tests |
| `parser/actor.rs` | 0 | No direct tests |
| `parser/binding.rs` | 0 | No direct tests |
| `parser/import.rs` | 0 | No direct tests |
| `parser/types.rs` | 0 | No direct tests |
| `parser/startup.rs` | 0 | No direct tests |

Many parser sub-modules are tested only indirectly through `program.rs` tests. Edge cases specific to each production may not be covered.

### 7.3 Semantic Module Has Few Tests
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/semantic/resolution.rs` (lines 733–825)  
The resolver has 8 test functions. They cover basic resolution of bindings, proc calls, imports, and error cases, but do not cover:
- Nested scope resolution
- Circular import detection
- Multi-module import scenarios (most tests are single-file)
- Private import error paths
- Complex path resolution with qualified names

### 7.4 `session.rs` Has No Tests
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/semantic/session.rs`  
The `Session::compile()` method has no tests. This is the main public API for driving compilation.

### 7.5 `lexer.rs` Has Very Few Tests
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/src/lexer.rs` (lines 208–406)  
Only 3 test functions, only covering the happy path.

### 7.6 `railc` Has Only a Trivial Test
**Severity: High**  
**File:** `/home/pontes/rail/railc/src/lib.rs` (lines 9–13)  
The only test is the default `it_works` test for the placeholder `add` function. No meaningful CLI or library tests.

---

## 8. Expression Language Gaps

### 8.1 No Mul/Div/Mod Arithmetic
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/ast.rs` (lines 279–291)  
The `BinaryOp` enum includes `Add` and `Sub` but not `Mul`, `Div`, or `Mod`. The Pratt parser (`expr.rs` lines 265–346) only registers infix operators for `+`, `-`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `&&`, `||`. Multiplication, division, and modulo are not supported.

This may be intentional for MVP, but it means the language cannot express basic arithmetic beyond addition and subtraction.

### 8.2 No String Operations
**Severity: Low**  
The lexer can parse string literals (`Token::String`) but there is no string concatenation, indexing, or any string operations in the expression grammar.

---

## 9. Architecture / Design Risks

### 9.1 `edition = "2024"` Is Very New
**Severity: Low**  
**File:** Both `Cargo.toml` files (line 4)  
Rust edition 2024 was stabilized in Rust 1.85 (February 2025). Users on older Rust toolchains (e.g., system-packaged Rust) will not be able to build the project. This is about 16 months old at the time of writing.

### 9.2 Version `0.0.0`
**Severity: Low**  
**File:** Both `Cargo.toml` files (line 3)  
The version `0.0.0` is non-standard. Cargo typically expects versions like `0.1.0` for initial development. This may interfere with tooling that expects semver parsing.

### 9.3 `ActorDef` Has No Name
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/src/ast.rs` (lines 360–370)  
The `ActorDef` struct has only `states` and `span` — no `name` field. The `actor_def_parser` does not parse a name for the actor. Actors are anonymous, which means they cannot be referenced or imported by name. This appears to be an intentional design choice (state machine as anonymous inline type within a composite), but it limits reusability.

### 9.4 `pretty.rs` Is Over 1000 Lines
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/src/pretty.rs` (1006 lines)  
This is the largest source file in the project. The `DisplayWith` trait and its ~25 implementations for AST types could be split per AST type or into sub-modules.

### 9.5 `cell` Choice for `NodeIdGen`
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/src/parser/mod.rs` (lines 62–81)  
`NodeIdGen` uses `Cell<u32>` instead of `AtomicU32`. The comment explains this is intentional (single-threaded parsing, cheaper), but if parsing is ever made parallel (e.g., multi-file compilation), this will need to change.

### 9.6 ParseState Arena Lifetime
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/src/parser/mod.rs` (lines 89–106)  
`ParseState` borrows the arena with a lifetime tied to `'bump`. When chumsky clones the state during backtracking (line 111–118), the clone shares the same arena. The comment notes "the ids will diverge, but only one clone wins." If both clones' IDs are somehow merged, there could be ID collisions or gaps.

---

## 10. Dependency Risks

### 10.1 Unused Dependency: `ariadne`
**Severity: Medium**  
**File:** `/home/pontes/rail/rail-core/Cargo.toml` (line 10)  
Pulls in `ariadne` 0.6.0 with no usage. Increases compile time and dependency surface for no benefit.

### 10.2 `chumsky` 0.13.0 Pre-1.0 API Stability
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/Cargo.toml` (line 9)  
`chumsky` is pre-1.0 (currently 0.13.x) and has a history of breaking API changes between minor versions. Upgrading may require significant parser rewrites.

### 10.3 `logos` 0.16.1 Pre-1.0
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/Cargo.toml` (line 8)  
Similarly pre-1.0 with potential for breaking changes.

### 10.4 `lasso` 0.7.3
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/Cargo.toml` (line 7)  
`lasso` 0.7.x has been stable, but the `multi-threaded` feature pulls in additional dependencies (`parking_lot`, `dashmap`) that may not be needed if compilation remains single-threaded.

### 10.5 `bumpalo` 3.20.3
**Severity: Low**  
**File:** `/home/pontes/rail/rail-core/Cargo.toml` (line 11)  
Pinned to a specific patch version (3.20.3 rather than `3`). This is fine but may miss security/bugfix updates unless actively managed.

---

## 11. Code Quality Observations

### 11.1 No `#[allow(...)]` Attributes Anywhere
**Severity: Low**  
No lint suppressions exist. This is a positive signal — no suppressed warnings — but also means `cargo clippy` has not been run consistently, as many of these files likely trigger warnings.

### 11.2 No `unsafe` Code
**Severity: N/A (positive)**  
Zero `unsafe` blocks found in the codebase. All code is safe Rust.

### 11.3 Clean Module Structure
**Severity: N/A (positive)**  
Despite concerns above, the codebase has clean module boundaries: AST is separated from parsing, semantic analysis is separated from the session, and pretty-printing is a standalone module.

---

## 12. Summary of Action Items by Priority

### Before First Release
- [ ] **High** — Create `railc/src/main.rs` with CLI entrypoint
- [ ] **High** — Add CI configuration (GitHub Actions or similar)
- [ ] **High** — Add `.gitignore`
- [ ] **High** — Write integration tests for `Session::compile()`
- [ ] **Medium** — Remove or wire up `ariadne` dependency
- [ ] **Medium** — Add `DuplicateDefinition` error to `ResolutionErrorKind`
- [ ] **Medium** — Replace `.expect()` in `resolution.rs` with proper error propagation

### Before LSP Server Work
- [ ] **Medium** — Replace global `ThreadedRodeo` with session-scoped interner
- [ ] **Medium** — Implement proper error diagnostics with `ariadne`

### Quality Improvements
- [ ] **Medium** — Add `Mul`, `Div`, `Mod` to `BinaryOp`/Pratt parser
- [ ] **Medium** — Add license (`Cargo.toml` `license` field + `LICENSE` file)
- [ ] **Medium** — Implement or remove `unit.rs`
- [ ] **Medium** — Add direct unit tests for all parser sub-modules
- [ ] **Low** — Add `rustfmt.toml`, `clippy.toml`
- [ ] **Low** — Set meaningful version number (e.g., `0.1.0`)
- [ ] **Low** — Split `pretty.rs` into per-type modules

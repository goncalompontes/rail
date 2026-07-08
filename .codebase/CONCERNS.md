# Concerns, Technical Debt & Known Issues

> **Generated**: 2026-07-08 — Factual analysis of the Rail codebase.
> **Project**: Rail DSL compiler (v0.0.0, pre-release, active CS thesis development)

---

## 1. TODO / FIXME / HACK Markers

Found in production source code (excluding `.codebase/`, `.planning/`, `research/`, and `AUDIT.jsonl`):

| File | Line | Content |
|------|------|---------|
| `rail-core/src/optimizer/mir.rs` | 635 | `// TODO(R1): When if-expressions are parsed, build a TempId→Ty map during verification to correctly resolve Branch cond types.` |
| `rail-core/src/codegen/exrail/lower.rs` | 188 | `// TODO: emit Inst::Start/StartShared/SendLoco(seq_id) once the mapping exists` |
| `rail-core/src/recode/typechecker.rs` | 105 | `// TODO: check_proc(&mut ctx, def);` — type checking logic for procs is stubbed out |

Total: **3** production TODO markers. Low density — the codebase is actively developed and TODOs are cleaned up promptly.

---

## 2. Technical Debt

### 2.1 Duality: `semantic/` vs `recode/`

The codebase has **two parallel semantic analysis modules**:

| Aspect | `semantic/` | `recode/` |
|--------|-------------|-----------|
| Files | 13 files (4282 SLOC) | 12 files (1804 SLOC) |
| Largest file | `checker.rs` (2040 lines) | `env.rs` (563 lines) |
| Status | Complete, wired into `Session::compile()` | In-progress rewrite, not yet wired |
| Public API | Exported via `pub mod semantic` | Exported via `pub mod recode` |
| Tests | 502 total in project (shared) | None dedicated |

The `recode/` module does **not** appear to be used anywhere in the compilation pipeline — no crate imports it. The `typechecker.rs` has a stubbed `check_proc` call (`// TODO: check_proc(&mut ctx, def);`). This suggests an ongoing rewrite that hasn't yet reached feature parity with `semantic/`.

**Risk**: Dual-maintenance burden. Changes to `semantic/` must also be reflected in `recode/` if the intent is to replace it, or `recode/` may become dead code if abandoned.

### 2.2 CLI Has a Placeholder `lib.rs`

`railc/src/lib.rs` contains nothing but a placeholder `add` function:
```rust
pub fn add(left: u64, right: u64) -> u64 {
    left + right
}
```
The actual CLI entry point is `railc/src/main.rs`, not the library. This suggests the library module was auto-generated or left over from a template.

### 2.3 Suppressed Clippy Lints

**Global** (in `rail-core/src/lib.rs`):
| Suppression | Rationale | Risk |
|-------------|-----------|------|
| `clippy::too_many_lines` | Compiler functions are long | May hide functions that should be refactored |
| `clippy::module_name_repetitions` | Rail-core naming style | May hide unnecessarily redundant names |
| `clippy::similar_names` | Short variables | May hide genuinely confusing naming |
| `clippy::cast_possible_truncation` | `usize→u32` conversions | Potential silent truncation on 64-bit platforms |
| `clippy::cast_sign_loss` | Signed→unsigned casts | Potential sign loss bugs |
| `clippy::cast_precision_loss` | Int→float casts | Potential precision loss |

**Per-file** (in `codegen/exrail/lower.rs`):
- `clippy::collapsible_if`, `collapsible_match`, `single_match`

**Per-file** (in `codegen/exrail/tests.rs`):
- `clippy::no_effect_underscore_binding`, `used_underscore_binding`, `clone_on_copy`, `unnecessary_cast`

**Per-function** (in `optimizer/intrinsic.rs`):
- `clippy::no_effect_underscore_binding`, `clippy::used_underscore_binding`

**Cognitive complexity threshold** is raised to 30 (`clippy.toml`), over the default of 25.

### 2.4 Large / Complex Files

| File | Lines | Concern |
|------|-------|---------|
| `semantic/checker.rs` | 2040 | Type checker — largest file, likely strongest candidate for splitting |
| `codegen/exrail/tests.rs` | 1514 | IR type tests — pure test code, acceptable |
| `optimizer/mir.rs` | 1492 | MIR lowering — high complexity, handles the core lowering logic |
| `optimizer/passes/fold.rs` | 1176 | Constant folding pass |
| `semantic/resolver.rs` | 918 | Name resolution |
| `pretty/mod.rs` | 903 | Pretty printer |

These files exceed the codebase's own convention of 800-line maximum (from coding style rules).

### 2.5 Resolver Returns 4-Value Tuple

`Resolver::resolve()` returns a tuple of `HashMap<NodeId, ResolvedDef>, HashMap<PathBuf, ModuleData>, Vec<ResolutionError>, HashMap<NodeId, DefKind>` — suppressed with `#[allow(clippy::type_complexity)]`. The response type should be a struct.

### 2.6 `railc/src/lib.rs` Has a Test That Does Nothing

```rust
#[test]
fn it_works() {
    let result = add(2, 2);
    assert_eq!(result, 4);
}
```
This is the only test in `railc/`. It tests the unused library placeholder, not the CLI.

---

## 3. Unfinished Features

### 3.1 Codegen Status — PARTIALLY Complete

The codegen module (`codegen/exrail/`) is **wired into `Session::compile()`** (contrary to what the README stating "planned" would suggest). It has:
- Full IR type definitions with all 256 opcodes (`mod.rs`, 451 lines)
- MIR→EXRAIL lowering pass (`lower.rs`, 743 lines)
- EXRAIL text renderer (`render.rs`, 326 lines)
- Verification pass (`verify.rs`, 469 lines)
- IR type tests (`tests.rs`, 1514 lines)
- 14 E2E working tests (`e2e/working.rs`, 1739 lines)
- 17+ compatibility tests (`e2e/compatibility.rs`, 1005 lines — gated behind `e2e-compat` feature)

**Known gaps in codegen:**
- `Launch`, `Fork`, `Send` MIR ops are not lowered to EXRAIL (`lower.rs:188`: `// TODO: emit Inst::Start/StartShared/SendLoco(seq_id) once the mapping exists`)
- Actor/state machine lowering not implemented
- `if`/`else` expressions not implemented in parser (tests ignored)

### 3.2 Deferred Parser Features

All have tokens lexed or AST types declared but no parser combinator wired:

| Feature | State | Ignored Tests |
|---------|-------|---------------|
| `if`/`else` expressions | No parser combinator | 4 tests in `checker.rs`, 1 in `mir.rs` |
| Float literals | `Literal::Float(f64)` in AST, no lexer regex | 1 test in `checker.rs` |
| String literals in expr context | `Token::String` lexed, no parser wiring | — |
| `for` loops | Keyword lexed | — |
| `automation` blocks | Keyword lexed | — |
| `layout { }` | Keyword lexed | — |
| `pin` declarations | Keyword lexed | — |

### 3.3 Code Quality Notes from Phase 7 Audit

From `.planning/phases/phase-7/AUDIT.md`:
- Type errors use `SimpleSpan::new((), 0..0)` instead of real source locations
- `lower_expr` calls `expect()` and `panic!()` on unresolved paths and indirect calls — should return `Result` instead
- The CLI crate is a library crate with a placeholder `add` function

---

## 4. Safety Considerations

### 4.1 `unsafe` Usage

**4 instances**, all in `codegen/exrail/tests.rs`, all using `core::mem::transmute::<u8, Opcode>(0)` to construct an `Opcode` value for Display trait testing:
- Lines 46-47, 130, 161, 170

All are in test code with a safety comment: `"Safety: We're only checking whether the discriminant produces a valid Display representation."`

**No `unsafe` in production code.** This is good.

### 4.2 `unwrap()` / `expect()` / `panic!()` / `unreachable!()`

**`unwrap()`**: ~109 occurrences, mostly in test code (`#[cfg(test)]`). In production code:
- `semantic/resolver.rs:789` — `parser::program::program_parser().unwrap()` (test-only helper)
- `semantic/resolution_error.rs:122,233` — `span.unwrap()` in error display code
- `optimizer/passes/cfg.rs:44,98` — `block.get_mut(block_id).unwrap()` in CFG builder
- `optimizer/passes/mod.rs:54` — `calls.get_mut(caller_id).unwrap()` in call graph

**`expect()`**: ~11 occurrences in production code:
- `semantic/resolver.rs:423` — `self.type_ribs.last_mut().expect("no type rib")`
- `recode/rib.rs:56,64` — `self.stack.pop().expect(...)`, rib stack access
- `recode/env.rs:207,267,300` — `module.expect("internal error: ...")`
- Various test helpers with `expect("compilation should succeed")`

**`panic!()`**: ~19 occurrences, all in **test code** (`#[cfg(test)]` or `#[test]` functions). No production `panic!()`.

**`unreachable!()`**: 0 occurrences.
**`todo!()`**: 0 occurrences.
**`unimplemented!()`**: 0 occurrences.

**Assessment**: `unwrap()`/`expect()` in production code is limited (< 20 sites), but some are in paths that could be reached by malformed compiler output. No unmitigated danger zones.

### 4.3 Cast Safety

6 clippy suppressions for various cast types. The `cast_possible_truncation` suppression (allowing `usize→u32`) is the most concerning — on 64-bit platforms, this silently truncates, though in practice the compiler works with source text under 4GB in size.

---

## 5. Test Coverage Gaps

### 5.1 Missing CLI Tests

`railc/` has exactly **1 test** — testing the placeholder `add` function, not the CLI. The actual CLI entry point (`main.rs:79 lines`) has zero tests:
- No argument parsing tests
- No integration tests for the CLI binary
- No tests for diagnostic rendering
- No tests for error exit codes

### 5.2 Ignored Tests

**6 tests** are marked `#[ignore]` — all tied to unimplemented parser features:
- 4 type checker tests for if-expressions
- 1 type checker test for float literals
- 1 MIR lowering test for if-expressions

### 5.3 `e2e-compat` Feature Gate

The compatibility tests (`e2e/compatibility.rs`, 1005 lines, 17+ tests) are gated behind `#[cfg(feature = "e2e-compat")]`. This means they are **not run** by default `cargo test`. They require an explicit `--features e2e-compat` flag.

### 5.4 Empty Test Directories

All 6 test subdirectories under `rail-core/tests/` are **completely empty**:

| Directory | Purpose | Status |
|-----------|---------|--------|
| `tests/snapshots/` | Snapshot test fixtures | Empty |
| `tests/regression/` | Regression test cases | Empty |
| `tests/crashes/` | Crash regression inputs | Empty |
| `tests/exrail_fixtures/` | EXRAIL reference output | Empty |
| `tests/fixtures/` | Test data files | Empty |
| `tests/helpers/` | Test helper modules | Empty |

---

## 6. Dependency Risks

| Dependency | Version | Notes |
|------------|---------|-------|
| `logos` | 0.16.1 | Mature tokenizer; latest is 0.17.x — one minor version behind |
| `chumsky` | 0.13.0 | Parser combinator library; latest is 0.14.x — one major version behind |
| `bumpalo` | 3.20.3 | Arena allocator; actively maintained, latest is 3.20.x — up to date |
| `lasso` | 0.7.3 | String interner; latest is 0.8.x — one minor version behind |
| `ariadne` | 0.6.0 (rail-core), 0.4.x (railc) | Diagnostic rendering. **Version mismatch**: rail-core uses 0.6.0, railc uses 0.4.x. This may cause API incompatibility or duplicate crate versions in the dependency tree. |
| `slotmap` | 1.1.1 | Stable, minimal maintenance needed |
| `smolvec` | 1.0.0 | Obscure crate. Not widely used — single point of maintenance risk |
| `walkdir` | 2.5.0 | Standard file-walking crate; stable |
| `either` | 1.16.0 | Stable utility crate |

**Key risks:**
1. **ariadne version mismatch** between rail-core (0.6.0) and railc (0.4.x) — confirmed difference from the Cargo.toml files
2. **smolvec** — niche crate with potential maintenance risk
3. **chumsky 0.13.0** — one major version behind; 0.14.x may have breaking API changes that would require migration work
4. **logos 0.16.1** — behind the latest 0.17.x release

---

## 7. Build & Infrastructure Concerns

### 7.1 Pre-Release Version

Version `0.0.0` — no semantic versioning stability. Breaking changes can land at any time. Suitable for a thesis project; external consumers should pin to a specific commit.

### 7.2 No Coverage Tracking

- No coverage tool (`tarpaulin`, `cargo-llvm-cov`) is configured
- No CI coverage gate
- Actual line coverage is unknown

### 7.3 CLI Limitations

The current `railc` CLI only accepts a single source file:
```
Usage: railc <source-file>
```
No support for:
- `--output` / `-o` flag
- Multiple input files
- Compilation flags (warnings, optimization levels)
- Library mode
- Stdlib path configuration

The CLI reads `main.rail` from the source directory and requires a `main.rail` file — but the usage message says `<source-file>`. There's a **documentation/discrepancy** — the argument is the source directory, not a file.

### 7.4 No `.rail` Source Files in Repository

There are **zero `.rail` example files** in the repository. The only `.rail` sources are the embedded stdlib files (`stdlib/*.rail`). This means:
- No example programs for users
- No end-to-end test fixtures
- No sample outputs to regression-test against

### 7.5 Rust Edition

Uses `edition = "2024"` in workspace `Cargo.toml`, which is **nightly-only** (not yet stabilized). This requires all developers to use a nightly Rust toolchain (confirmed in `README.md` and `CONTRIBUTING.md`).

---

## 8. Architectural Concerns

### 8.1 `recode/` Module Integration

The `recode` module is publicly exported (`pub mod recode;` in `lib.rs`) but appears to be **unused** by the compilation pipeline. The `Session::compile()` method exclusively uses `semantic/` types. This means:
- `recode/` is either an in-progress replacement for `semantic/`
- Or experimental code that was prematurely publicized

Either way, the public API surface is larger than the working compiler needs, and dual modules create confusion for new contributors.

### 8.2 No LSP / IDE Support

No LSP server exists. The compiler provides output only through `ariadne` terminal diagnostics. No:
- JSON diagnostic output format
- Language server protocol implementation
- Editor integration

### 8.3 Single-File Compilation Model

The compiler compiles a single `main.rail` file with imports resolved relative to the source directory. There is no:
- Module system beyond flat file imports
- Workspace / project file concept
- Package management
- Library mode for reusing compiled modules

---

## 9. Summary of Severity Rankings

| Issue | Severity | Category |
|-------|----------|----------|
| `recode/semantic` duality | **High** | Technical Debt — dual maintenance, confusion |
| CLI has 0 tests | **High** | Test Gap — breakage risk on CLI changes |
| `ariadne` version mismatch | **Medium** | Build Risk — potential duplicate crate, API issues |
| 6 ignored tests | **Medium** | Feature Gap — deferred features may have bit-rotted |
| Empty test directories (6) | **Medium** | Test Gap — planned test infrastructure unpopulated |
| Version 0.0.0, edition 2024 | **Medium** | Stability — no guarantees, nightly-only toolchain |
| Production `unwrap()`/`expect()` | **Low** | Safety — limited scope but could cause panics on bad input |
| `unsafe` in tests only | **Low** | Safety — acceptable, documented |
| No `.rail` example files | **Low** | Documentation — nice-to-have for onboarding |
| No coverage tracking | **Low** | Process — acceptable for thesis-stage project |
| `smolvec` niche dependency | **Low** | Dependency Risk — small crate, easy to vendor if abandoned |
| Chumsky/logos lagging | **Low** | Dependency Risk — stable enough, no urgency to upgrade |

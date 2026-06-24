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
Perform a code review of Phase 7 (architecture audit + improvements) in the rail compiler at /home/pontes/rail.

## Changed files (12+ files across the pipeline)

1. **`Cargo.toml`** (root) — added `resolver = "3"`
2. **`rail-core/Cargo.toml`** — removed ariadne, indexmap, itertools
3. **`rail-core/src/ast.rs`** — added Literal::Unit variant
4. **`rail-core/src/semantic/hir.rs`** — added Debug derives on HirProgram, HirItem
5. **`rail-core/src/semantic/type_check.rs`** — collapsed 4 collapsible_if, added Literal::Unit arm, fixed doc link
6. **`rail-core/src/semantic/session.rs`** — added Default impl for Session
7. **`rail-core/src/semantic/resolution.rs`** — added Default for Resolver, removed buffer param, fixed borrow_deref_ref
8. **`rail-core/src/optimizer/mir.rs`** — added Default for MirLower/MirVerify, fixed explicit_auto_deref, collapsed 4 collapsible_if, added LowerError enum, converted panics to Result
9. **`rail-core/src/parser/mod.rs`** — added Default for NodeIdGen, fixed doc link
10. **`rail-core/src/parser/import.rs`** — fixed let_and_return
11. **`rail-core/src/pretty.rs`** — added Default for PrettyCtx, added Literal::Unit arm
12. **`rail-core/src/unit.rs`** — added doc comment

## Review criteria
- **MirLower Result**: Correct propagation? No panics remaining?
- **Literal::Unit**: All match arms covered? No missing sites?
- **Clippy fixes**: Were they mechanical or could they introduce logic issues?
- **Unused deps removal**: Correct identification?
- **Overall quality**: Any new issues introduced?

Return PASS if no CRITICAL or HIGH findings, FAIL otherwise.

---

ASSISTANT:
Let me check if the dependency removals and remaining deps are correct, and also verify that the project compiles.

---

ASSISTANT:
Good, the project compiles. Let me check a few more things — clippy warnings, test results, and whether all modules are properly registered.

---

ASSISTANT:
Let me do a final check for any match sites on `Literal` I might have missed, and check if the `unit.rs` module purpose is clear.

---

ASSISTANT:
Let me verify one more potential concern — the `resolver = "3"` in Cargo.toml:

---

ASSISTANT:
All checks are complete. Here is the full review.

---

## Code Review Report

### ✅ PASS

No CRITICAL or HIGH findings were discovered. The Phase 7 changes are sound.

---

### Detailed Findings by Criterion

#### 1. MirLower Result Propagation — ✅ Clean

- `MirLower::lower()` returns `Result<MirProgram, LowerError>`. All error paths use `?` — no `unwrap()`, `expect()`, or `panic!()` remain.
- `LowerError` enum (`UnresolvedName`, `IndirectCall`) is exhaustive for current lowering logic.
- The `LowerError` type implements `Debug`, `Display`, and `std::error::Error` — correct for idiomatic Rust error handling.

#### 2. Literal::Unit — ✅ Fully Covered

Two production match sites on `Literal`:

- **`type_check.rs:649`** — `match lit { Int, Float, Bool, String, Unit }` — all 5 variants covered.
- **`pretty.rs:104`** — `match self { Int, Float, Bool(true), Bool(false), String, Unit }` — all 5 variants covered (Bool split on true/false is equivalent, no missing arm).

Production uses of `Literal::Unit`:
- `mir.rs:408` — empty block result fallback (`None => Value::Const(Literal::Unit)`)
- `mir.rs:560` — else-less if-expression result

No exhaustive match on `Literal` exists outside these two sites — all other references are in test code or constructor calls.

#### 3. Clippy Fixes — ✅ Mechanical, No Logic Impact

| Lint | File | Assessment |
|------|------|------------|
| `collapsible_if` (×4) | `type_check.rs` | Nested `if` inside `if let` merged into let-chains (`if let Some(x) = expr && cond`). Semantics identical. |
| `collapsible_if` (×4) | `mir.rs` | Same pattern — let-chain consolidation. No behavior change. |
| `borrow_deref_ref` | `resolution.rs` | Removed unnecessary explicit deref of `&&ImportDecl`. Mechanical. |
| `explicit_auto_deref` | `mir.rs` | Removed unnecessary `*` on deref that compiler would do automatically. Mechanical. |
| `let_and_return` | `parser/import.rs` | Collapsed `let parser = ...; parser` into direct expression. Mechanical. |

**5 pre-existing clippy warnings remain** (unused import, `clone_on_copy`, `len_zero` ×3) — all in code not touched by Phase 7.

#### 4. Unused Deps Removal — ✅ Correct

Confirmed via grep: `ariadne`, `indexmap`, `itertools` have zero imports in `rail-core/src/`. Removal is correct.

Remaining deps are all verified in use:

| Dep | Usage |
|-----|-------|
| `lasso` | `Spur` type throughout AST, interner |
| `logos` | `lexer.rs` — `#[derive(Logos)]` on Token |
| `chumsky` | Parser combinators, `SimpleSpan`, `Parser` trait |
| `bumpalo` | Arena allocation in parser, type_check |
| `either` | `Either` type in parser combinators (binding, composite, expr) |
| `slotmap` | `new_key_type!`, `SlotMap<BlockId, BasicBlock>` in MIR |

#### 5. Default Implementations — ✅ All Safe

All six new `Default` impls delegate to `new()` constructors that cannot fail (pure initialization of fields with trivial defaults). No heap allocation, no I/O, no error paths.

#### 6. Build & Test — ✅ Clean

- `cargo build` — passes without errors
- `cargo test` — 172 passed, 0 failed, 7 ignored (all correctly documented as "not yet supported by parser")

---

### Summary

Phase 7 is a clean architecture audit pass: it adds missing `Default` implementations, converts panics to `Result` in MIR lowering, adds the `Literal::Unit` variant with complete match coverage, removes three genuinely unused dependencies, and applies only mechanical clippy fixes. No new issues were introduced.
</conversation_update>

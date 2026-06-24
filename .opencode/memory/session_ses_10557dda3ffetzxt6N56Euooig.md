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
Audit the parser directory of the rail compiler at /home/pontes/rail for architecture and code quality.

Thoroughness: very thorough

## Modules to audit

### rail-core/src/parser/ (11 files)
- mod.rs (ParseState, NodeId, type aliases)
- expr.rs (Pratt expression parsing)
- stmt.rs (blocks and statements)
- program.rs (top-level program parser)
- proc.rs, binding.rs, composite.rs, import.rs, startup.rs, types.rs, actor.rs

**Audit for:**
1. ParseState design: arena + id_gen via Cell<u32>. Any issues?
2. BoxedParser type complexity: `BoxedParser<'tok, 'src, 'bump, I, O>` — any simplification possible?
3. Error handling: `Rich` error type — sufficient? Error recovery?
4. Pratt parser in expr.rs — correct precedence? Missing operators?
5. Recursive parsers (block, expr) — any stack safety issues?
6. Import parser — handles wildcard and selected imports?
7. Any dead parser code (features defined in AST but never parsed)?
8. Consistency across sub-parsers — same patterns used everywhere?
9. Missing parser features from the grammar (if-expressions, float/string literals)?
10. MapExtra pattern usage — is it clean?

For each finding, return:
- Severity: HIGH / MEDIUM / LOW / INFO
- Category: data-structures / type-safety / invariants / best-practices / compiler-patterns / dead-code
- Description
- Recommendation
- Effort: small / medium / large

---

ASSISTANT:
I'll start by exploring the parser directory structure and reading all files. Let me do this in parallel batches.

---

ASSISTANT:
Now let me read the AST definitions and lexer to cross-reference what's parsed vs what's defined.

---

ASSISTANT:
Let me also check the grammar specs and any existing documentation about what should be parsed.

---

ASSISTANT:
Let me check a few more things: string literals in the parser, float literals, and the 'for' keyword usage.

---

ASSISTANT:
Let me check one more thing — the MIR and semantic passes to see what AST features are consumed but might not be produced by the parser.

---

ASSISTANT:
Now I have all the data needed for a thorough audit. Let me compile the findings.

---

ASSISTANT:
## Parser Audit: rail-core/src/parser/

I've read all 11 parser files, the AST (`ast.rs`), the lexer (`lexer.rs`), and cross-referenced downstream consumers (resolution, type_check, pretty, MIR). Here are the findings.

---

### 1. ParseState Design: arena + id_gen via `Cell<u32>`

**Verdict: Sound, with one minor concern.**

The architecture follows rustc's `NodeId` pattern correctly:
- `Cell<u32>` is the right choice for single-threaded parsing (no atomic overhead, `Clone` for backtracking works).
- `ParseState::clone()` creates an independent `NodeIdGen` — the backtracked branch's generated IDs are discarded, which is harmless (IDs are monotonic but don't need to be contiguous).
- The `Inspector` impl with `Checkpoint = ()` is correct: chumsky's clone-based backtracking handles state restoration; the Inspector is just side-effect notification.

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| LOW | data-structures | `NodeIdGen::next()` can silently wrap at `u32::MAX`. Realistically unreachable for any compile unit, but no guard. | Add `debug_assert!(id < u32::MAX)` or use `u32::try_from(...)` if ever changed. Ignore for MVP. | small |

---

### 2. BoxedParser Type Complexity

**Verdict: Chumsky-enforced, but one simplification is possible.**

`BoxedParser<'tok, 'src, 'bump, I, O>` repeats the same 3-lifetime constraint with identical bounds (`I: ValueInput<'tok, Token=Token<'src>, Span=SimpleSpan>`) across every single function. This is boilerplate-heavy but inherent to chumsky's design.

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| INFO | best-practices | Every parser function repeats the same 5-line where-clause (~12 times). | Create a helper trait alias: `trait ParserInput<'tok, 'src, 'bump>: ValueInput<'tok, Token=Token<'src>, Span=SimpleSpan> + 'tok` and use `I: ParserInput<'tok, 'src, 'bump>` instead. Significantly reduces boilerplate. | small |
| INFO | best-practices | `MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>` is repeated ~30 times verbatim. | Add `type ParserMapExtra<'a, 'b, I, 'tok, 'src, 'bump> = MapExtra<'a, 'b, I, Extra<'tok, 'src, 'bump>>` and use `&mut ParserMapExtra<'_, '_, I, 'tok, 'src, 'bump>`. | small |

---

### 3. Error Handling

**Verdict: Functional but minimal — no error recovery.**

`Rich<'tok, Token<'src>>` gives secondary labels and nice diagnostics, but:

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| MEDIUM | compiler-patterns | **No error recovery.** A parser fails on the first error and reports all remaining input as "unexpected." No `or(just(...)).rewind()` or labeled `Parser::labelled()` calls to give contextual error messages. | Add `Parser::labelled("expected expression")`, `Parser::labelled("expected type")`, etc. on key choice nodes. For recovery, wrap top-level items with `Parser::recover_via(...)` or similar. | medium |
| LOW | compiler-patterns | `import_parser` does not produce a `NodeId` for `ImportDecl::Wildcard` (line 49: `ImportDecl::Wildcard { path, span: e.span() }` — no id field). `ImportDecl::Selected` also lacks an id. Downstream passes cannot index import declarations in side tables. | Add `id: NodeId` to `ImportDecl` variants. Minor AST change. | small |

---

### 4. Pratt Parser — Precedence Correctness

**Verdict: Correct but incomplete for realistic use.**

Precedence table as implemented:

| Level | Assoc | Operators |
|-------|-------|-----------|
| 0 | left | `or` |
| 1 | left | `and` |
| 2 | left | `==`, `!=`, `<`, `>`, `<=`, `>=` |
| 3 | left | `+`, `-` |

This matches the specified `BinaryOp` enum (no `Mul`/`Div`/`Mod` variants exist), so the parser is consistent with its AST. The ordering is reasonable (arithmetic > comparison > logical).

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| LOW | invariants | `Int(u64)` is cast directly via `n as i64`. If a user writes `99999999999999999999` (u64 > i64::MAX), this silently produces a negative value. | Use `i64::try_from(n).unwrap_or_else(|_| panic!("integer literal exceeds i64 range at {}", span))` or saturating conversion. | small |

---

### 5. Recursive Parsers — Stack Safety

**Verdict: Likely safe for realistic inputs, but unverified.**

The recursion chain is: `pratt_parser` → `atom_parser_inner` → `block_parser` → `stmt_parser` (recursive) → `expr_parser` (via recursive). Chumsky's `recursive` combinator should handle this, but:

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| LOW | best-practices | The `stmt_parser` inside `block_parser` uses `recursive(|stmt| ...)` which enables deeply nested blocks. Chumsky's recursive combinator uses heap-allocated closures, avoiding native stack frames per level. However, a test with 10,000 nested braces is absent. | Add a regression test with deeply nested blocks (1000+ levels) to verify no stack overflow. | small |

---

### 6. Import Parser

**Verdict: Correct for both wildcard and selected imports.**

- `import foo::bar` → `ImportDecl::Wildcard { path, span }` — correct.
- `import foo::{A, B}` → `ImportDecl::Selected { path, names }` — correct.
- Rejects bare `import` (tested).
- Edge case: `import foo::{}` is syntactically valid but semantically empty. The parser accepts it.

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| INFO | invariants | `import foo::{}` (empty selected import) is accepted. Should produce a warning at minimum. | Deferred — could reject at parse time or validation time. | small |

---

### 7. Dead Parser Code (AST features defined but never parsed)

**This is the most significant finding group.**

| Severity | Category | Finding | Recommendation | Effort |
|----------|----------|---------|---------------|--------|
| **HIGH** | dead-code | **`if`-expressions are defined in AST** (`ExprKind::If`), handled by resolution, type_check, pretty, and MIR — but **completely absent from the parser**. Any source containing `if` will lex as `Token::If` and then fail to parse. | Add `if_expr_parser` in `expr.rs` and integrate into the pratt/precedence chain. | medium |
| **HIGH** | dead-code | **String literals (`Literal::String`)** are defined in AST, handled in type_check and pretty, and the **lexer produces `Token::String`** — but the parser's `literal_parser` never matches on it. String literals cannot appear in any parsed expression. | Add `Token::String(s)` arm to `literal_parser`. | small |
| **MEDIUM** | dead-code | **Float literals (`Literal::Float`)** are defined in AST, handled in type_check and pretty, but the **lexer has no `Token::Float` regex** and the parser has no float support. Cannot parse floating-point values. | Add `#[regex("[0-9]+\\.[0-9]+")]` to lexer and a parser arm. | small |
| MEDIUM | dead-code | **Lexer tokens defined but never used in parser:** `Token::For`, `Token::Layout`, `Token::Automation`, `Token::Pin`, `Token::Impl`. These are speculative language features that are dead code in the lexer. | Either remove them or add a `todo!()` parser arm so the intent is explicit. | small |
| INFO | dead-code | `ExprKind::Paren` is parsed (grouped expressions) and works. `ExprKind::Paren` wrapper exists but is transparent to name resolution. This is fine. | No action needed. | — |

# Workstream 1 — Parser Completeness & Error Recovery

## Files Analyzed (14 parser files + lexer + AST)

All 14 files under `rail-core/src/parser/` plus `rail-core/src/lexer.rs` and `rail-core/src/ast.rs`.

---

## Finding 1: Error Recovery — NO `recover()` Combinator Usage

**Severity: MEDIUM**

None of the 14 parser files use chumsky's `recover()` combinator. Every parser relies on chumsky's default error behavior — on encountering an unexpected token, the parser stops and returns a single `Rich` error. There is no error recovery (skipping to the next statement boundary, bracket matching, or producing diagnostics for multiple errors in one pass).

Files checked (zero `recover()` calls in all):
- `mod.rs`, `program.rs`, `expr.rs`, `stmt.rs`, `proc.rs`, `automation.rs`, `composite.rs`, `binding.rs`, `actor.rs`, `route.rs`, `startup.rs`, `import.rs`, `types.rs`, `util.rs`

**Consequence:** A file with multiple syntax errors only reports the first one per parse attempt. This is typical for early-stage compilers but significantly impacts UX during iterative development.

**Recommendation:** Add `recover()` strategies at least at the top-level item boundary (`program.rs`) and statement boundary (`stmt.rs`) so that parsing can continue after local errors and collect multiple diagnostics in a single pass. Typical chumsky pattern:
```rust
item_parser.recover(
    skip_then_retry_until([]).then_ignore(empty())  // skip to next item
)
```

---

## Finding 2: `if`/`else` Expressions Are NOT Parsed

**Severity: CRITICAL**

| Component | Status |
|-----------|--------|
| `Token::If` / `Token::Else` | ✓ Defined in lexer |
| `ExprKind::If { cond, then, else_ }` | ✓ Defined in AST |
| **Parser produces `ExprKind::If`** | **✗ NOT IMPLEMENTED** |

Neither `Token::If` nor `Token::Else` appears anywhere in the 14 parser files. The `atom_parser_inner()` in `expr.rs` does not include an `if` expression parser. The `pratt_parser` only handles binary operators. There is no `if` expression parser anywhere in the codebase.

This means **any Rail source code using `if` expressions will fail to parse**, despite both the lexer and AST being prepared for them.

**Reproduction test** (will fail):
```
proc test() -> Bool { if x == 1 { true } else { false } }
```

---

## Finding 3: Float Literals Defined but Unparseable

**Severity: HIGH**

| Component | Status |
|-----------|--------|
| `Literal::Float(f64)` | ✓ Defined in AST |
| `Token` for floats | **✗ NO FLOAT TOKEN in lexer** |
| Parser for float literals | **✗ NOT IMPLEMENTED** |

The lexer only has `Int(u64)` with regex `[0-9]+`. There is no float token regex (e.g., `[0-9]+\.[0-9]+`). The `literal_parser()` in `expr.rs` only handles `Int`, `Bool`, `String`, and `Char` — no float branch.

The downstream pipeline (recode/hir.rs, recode/typechecker.rs, recode/passes/const_fold.rs) fully supports `Value::Float(f64)` with constant folding, type checking, and comparisons. But **float literals can never be produced by the parser**.

This is a known issue — the old semantic checker has an `#[ignore = "Float literals not yet supported by the parser"]` test at `semantic/checker.rs:1602`.

---

## Finding 4: Missing Arithmetic Operators `*`, `/` `%`

**Severity: MEDIUM**

| Operator | Token | BinaryOp variant | Parser |
|----------|-------|------------------|--------|
| `+` | `Token::Plus` | `BinaryOp::Add` | ✓ Pratt (prec 3) |
| `-` | `Token::Minus` | `BinaryOp::Sub` | ✓ Pratt (prec 3) |
| `*` | **None** (Token::Star used for wildcard) | `BinaryOp` has no Mul | ✗ |
| `/` | **None** | `BinaryOp` has no Div | ✗ |
| `%` | **None** | `BinaryOp` has no Rem | ✗ |

Only `Add` and `Sub` are supported for arithmetic. The `BinaryOp` enum (ast.rs:300) lists:
```
Or, And, Eq, Ne, Lt, Gt, Le, Ge, Add, Sub
```

No multiplication, division, or modulo. The `Star` token exists but is used exclusively for wildcard imports (`import foo::*`), not as a multiplication operator.

**Impact:** Rail programs cannot express multiplication or division at the source level. This may be intentional (EXRAIL targets don't need arithmetic), but it will surprise users.

---

## Finding 5: Orphaned Keyword Tokens (No Parser Support)

**Severity: INFO**

These tokens are defined in the lexer with appropriate `Display` formatting and appear in the keyword recognition list, but **none of them are referenced in any parser file**:

| Token | Likely Purpose | Status |
|-------|----------------|--------|
| `Token::For` | Loop constructs | Deferred |
| `Token::Impl` | Trait/interface impl | Deferred |
| `Token::Layout` | Top-level layout definition | Deferred |
| `Token::Pin` | Pin assignment/declaration | Deferred |
| `Token::If` | If expressions | **CRITICAL gap** (see Finding 2) |
| `Token::Else` | If expressions | **CRITICAL gap** (see Finding 2) |

These keywords are currently **reserved** (cannot be used as identifiers since logos prioritizes keyword patterns over the `Ident` regex), but attempting to use them in source code will produce parse errors.

---

## Finding 6: Lexer `Token::Error` Reaches the Parser

**Severity: LOW**

The parser entry point (`program_parser` in `program.rs` and `block_parser` in `stmt.rs`) receives tokens from `token_stream()`, which wraps `lex()` — NOT `lex_with_errors()`. The `lex()` function silently produces `Token::Error` for unrecognized characters.

When the parser encounters `Token::Error`, it will produce a chumsky `Rich` error that says something like "expected 'proc' but found `Token::Error`" rather than a helpful "invalid character '😀'" message.

**The recommended pattern is** to call `lex_with_errors()` first, check for `LexError` results, and only then pass tokens to the parser. The current code skips this validation.

**Impact:** Invalid character diagnostics are cryptic. Hidden behind `token_stream()`.

---

## Finding 7: Parser Panic Paths — None in Production Code

**Severity: INFO**

All `unwrap()`, `expect()`, and `panic!()` calls found in parser files are exclusively in `#[cfg(test)]` blocks. The production code has zero panic paths.

The `select!` macro used throughout (e.g., `select! { Token::Int(n) => n as i64 }`) is safe — in chumsky, if the token doesn't match, `select!` produces a parser error rather than panicking.

---

## Finding 8: Parser Combinator Correctness

**Severity: INFO** — no bugs found

Verified against each common pitfall:

| Pitfall | Check | Result |
|---------|-------|--------|
| Left-recursive parsers | Pratt parser uses chumsky's `recursive()` + `pratt()` with `infix(left(...))` | ✓ Correct |
| Infinite loops from `repeated()` | All uses bounded by explicit input consumption | ✓ Correct |
| Overly permissive parsers | `expr_stmt` correctly accepts any expression; `choice()` ordering is unambiguous due to distinct keyword prefixes | ✓ Correct |
| Missing semicolons | `let_binding`, `launch`, `fork`, `send`, `expr_stmt` all require `Token::Semicolon` | ✓ Correct |
| Block tail expression | `repeated()` + `or_not()` handles optional tail correctly | ✓ Correct |

---

## Finding 9: Syntax Coverage — All Statement and Item Types Present

**Severity: INFO**

Verified complete coverage:
- **Statements:** `Expr`, `Block`, `Binding`, `Launch`, `Fork`, `Send` — all present
- **Top-level items:** `Automation`, `Binding`, `Composite`, `Import`, `Proc`, `Route`, `Startup` — all present
- **Expressions:** `Lit`, `Path`, `Block`, `Field`, `Call`, `MethodCall`, `Binary`, `Unary`, `Paren` — all present (except `If` — see Finding 2)
- **Binding kinds:** `Const(Expr)`, `Init(InitExpr)` with `Positional` and `Named` fields — all present

---

## Finding 10: Multi-byte Character Handling

**Severity: LOW**

The char literal regex `'[^'\\]'` matches single bytes between quotes — multi-byte UTF-8 characters like `'ç'` produce `Token::Error`. This is explicitly documented as "single printable ASCII characters only" in the lexer.

String literals `"[^"]*"` can contain multi-byte characters since the regex is purely delimited.

**Impact:** Correct behavior per specification, but limits internationalization.

---

## Summary Table

| # | Finding | Severity | File(s) |
|---|---------|----------|---------|
| 1 | No `recover()` combinator anywhere | MEDIUM | All 14 parser files |
| 2 | `if`/`else` expressions not parsed | **CRITICAL** | `expr.rs` |
| 3 | Float literals: AST-ready, lexer+parser missing | **HIGH** | `lexer.rs`, `expr.rs` |
| 4 | Missing `*`, `/`, `%` arithmetic operators | MEDIUM | `lexer.rs`, `ast.rs`, `expr.rs` |
| 5 | Orphaned keyword tokens (`for`, `impl`, `layout`, `pin`) | INFO | `lexer.rs` |
| 6 | `Token::Error` from lexer reaches parser unvalidated | LOW | `lexer.rs` (`token_stream`) |
| 7 | No panic paths in production parsing code | INFO | All parser files |
| 8 | Parser combinator patterns are correct | INFO | All parser files |
| 9 | All statement and item types have parser support | INFO | `stmt.rs`, `program.rs` |
| 10 | Multi-byte chars limited in char literals | LOW | `lexer.rs` |

---

## Files to Read Before Making Changes

- `rail-core/src/parser/expr.rs` — add `if` parser and float literal parser
- `rail-core/src/lexer.rs` — add float token regex
- `rail-core/src/ast.rs` — verify BinaryOp, ExprKind completeness
- `rail-core/src/parser/program.rs` — add `recover()` at item boundaries
- `rail-core/src/parser/stmt.rs` — add `recover()` at statement boundaries

## Ready to proceed: yes

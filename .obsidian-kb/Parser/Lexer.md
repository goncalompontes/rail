# Lexer

**File:** `loco-core/src/parser/lexer.rs`

The lexer is built with **logos** (v0.16.1), a zero-copy lexer generator.

```mermaid
flowchart LR
    subgraph Input["Input"]
        src["Rail source text (.rail)"]
    end

    subgraph lexer_pass["Lexer (logos)"]
        lex["lex(source) → Vec~(Token, Span)~"]
        lex_err["lex_with_errors(source)<br/>→ (tokens, Vec~Diagnostic~)"]
    end

    subgraph parser_pass["Parser (chumsky)"]
        tstream["token_stream(tokens)"]
        parse["parse_program(stream)<br/>→ Program&lt;'bump&gt;"]
    end

    subgraph Output["Output"]
        program["Program&lt;'bump&gt; (arena AST)"]
        errors["Vec&lt;Diagnostic&gt;"]
    end

    src --> lex
    lex --> tstream
    tstream --> parse
    parse --> program
    parse -.-> errors
    lex_err -.->|"not called<br/>by default"| errors

    style lex fill:#4a6fa5,color:#fff
    style lex_err fill:#e74c3c,color:#fff,stroke-dasharray:5 5
```

## Token Types

### Keywords (27)
```
automation, bool, char, composite, const, else, false, float, fork,
if, import, init, int, launch, loop, proc, public, route, send,
sensor, signal, startup, string, transit, true, turnout, unit
```

### Punctuation (16 tokens)
```
Plus(+), Minus(-), Star(*), Slash(/), Percent(%),
Eq(=), EqEq(==), Bang(!), BangEq(!=), Lt(<), Gt(>),
LtEq(<=), GtEq(>=), Arrow(=>),
Dot(.), Comma(,), Colon(:), Semicolon(;),
OpenParen('('), CloseParen(')'),
OpenBrace('{'), CloseBrace('}'),
OpenBracket('['), CloseBracket(']'),
Pipe(|), Ampersand(&)
```

### Literals
| Token | Examples |
|---|---|
| `Int(i64)` | `42`, `-7`, `0` |
| `Float(f64)` | `3.14`, `-0.5` |
| `Bool(bool)` | `true`, `false` |
| `String(Spur)` | `"hello"`, `"multi word"` |
| `CharLiteral(char)` | `'x'`, `'\n'` |

### Other
- `Comment` — line comments (`//`) — error if not followed by newline
- `Whitespace` — skipped
- `Error` — lexing errors (unterminated strings, invalid chars)

### Identifiers
Regex: `(letter | '_') (letter | digit | '_')*` where letter includes Unicode letters. Max length: 64 chars.

## Key Functions

```rust
pub fn lex(source: &str) -> Vec<(Token, SimpleSpan)>
pub fn lex_with_errors(source: &str) -> (Vec<(Token, SimpleSpan)>, Vec<Diagnostic>)
```

The lexer does **not** skip comments — the parser handles that.

**Note:** The primary parser path (`lex()` / `token_stream()`) does **not** call the error-checked variant. Stray invalid characters surface as downstream parse errors, not dedicated lex diagnostics — unless a caller explicitly opts into `lex_with_errors`. See [[KnownIssues]].

## Attribute Syntax

Lexed as special tokens (not keyword-based):
- `#![allow(dead_code)]` — module-level
- `#[intrinsic(Name)]` — proc-level attribute (populated on `ProcDef` but **never read** downstream — see [[KnownIssues]])

## Reserved-but-Inert Keywords

The following keywords are lexed but have no parser production referencing them anywhere in `combinator/*`:
- `for` — reserved for loop syntax (not implemented)
- `impl` — reserved (unused)
- `layout` — reserved (unused)
- `pin` — reserved; natural user field name (higher collision risk)

See [[KnownIssues]].

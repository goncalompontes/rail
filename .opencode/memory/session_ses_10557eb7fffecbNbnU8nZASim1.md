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
Audit the frontend modules of the rail compiler at /home/pontes/rail for architecture and code quality.

Thoroughness: very thorough

## Modules to audit

### 1. rail-core/src/interner.rs
- Global string interner using `LazyLock<ThreadedRodeo>`
- `pub fn intern(s: &str) -> Spur` and `pub fn resolve(spur: Spur) -> &'static str`

**Audit for:**
- Is LazyLock<ThreadedRodeo> the right choice vs passing an interner through phases?
- Thread safety overhead for a single-threaded compiler?
- Any alternative patterns (lasso arena, byte-addressable interner)?
- Can Spur be type-safe (e.g., newtype for different namespaces)?

### 2. rail-core/src/lexer.rs  
- Logos-based lexer with Token<'src> enum
- Error token for unrecognized characters

**Audit for:**
- Token enum design: any improvements?
- Span handling: SimpleSpan from chumsky — any alternative?
- Error recovery patterns?

### 3. rail-core/src/ast.rs
- Arena-allocated AST with bumpalo
- Expr<'bump> as Copy handle (pointer + span + NodeId)
- NodeId(Cell<u32>) generator

**Audit for:**
- Is the `Expr<'bump>` Copy handle pattern correct and safe?
- Enum variant sizes (ExprKind), any oversized variants?
- NodeId design: Cell<u32> vs alternatives?
- Generic span type S — is this over-engineering?
- Any dead or unused types/variants?
- Pattern: manual constructors vs builder pattern?

For each finding, return:
- Severity: HIGH / MEDIUM / LOW / INFO
- Category: data-structures / type-safety / invariants / best-practices / compiler-patterns / dead-code
- Description
- Recommendation
- Effort: small / medium / large

---

ASSISTANT:
I'll start by loading the Rust codebase skill and reading all three files in parallel.

---

ASSISTANT:
Let me also check the `NodeId` definition and how these modules are used across the codebase.

---

ASSISTANT:
Now let me check how the parser actually uses the generic span type to understand if the `S` parameter is truly leveraged anywhere, and check the expr parser for the postfix operator handling.

---

ASSISTANT:
Now I have all the information needed. Here is the complete audit.

---

## Audit Result: rail-core Frontend Modules

### Module 1: `interner.rs` (12 lines)

#### HIGH: Thread-safe interner imposes overhead in single-threaded compiler

- **Category**: compiler-patterns
- **Description**: `LazyLock<ThreadedRodeo>` wraps every `get_or_intern` and `resolve` call behind `Arc<RwLock<...>>` synchronization. For a single-threaded compiler with no plans for parallel parsing, this is unnecessary. `ThreadedRodeo` uses a read-write lock internally (even `resolve` acquires a read lock), so every interner access pays atomic synchronization cost.
- **Recommendation**: Replace with `once_cell::sync::OnceCell<Rodeo>` + `std::sync::Mutex` (simpler), or better: pass a `&Rodeo` reference through the compiler pipeline. If a global static is desired, use `std::sync::LazyLock<Rodeo>` (the single-threaded `Rodeo` from lasso) wrapped in `std::sync::Mutex`. The global pattern itself is acceptable for MVP — rustc does the same with `Symbol` interners — but there's no reason to pay thread-safety costs.
- **Effort**: small

#### MEDIUM: No namespace-level type safety on `Spur`

- **Category**: type-safety
- **Description**: `Spur` is an opaque `u32` identifier. Downstream code uses `HashMap<Spur, ResolvedDef>` for value, type, and state namespaces, but nothing prevents an accidental cross-namespace lookup (e.g., passing a type-name `Spur` to a value-name lookup). Name resolution currently maintains three separate `Rib` objects for each namespace, but the `Spur` values themselves carry no namespace tag. The problem is latent — no bugs yet, but a future refactor could introduce confusion.
- **Recommendation**: Introduce newtype wrappers:
  ```rust
  #[derive(Clone, Copy, PartialEq, Eq, Hash)]
  pub struct ValueName(pub Spur);
  pub struct TypeName(pub Spur);
  pub struct StateName(pub Spur);
  ```
  This makes the three namespace maps type-distinct and prevents accidental cross-use at compile time. For MVP, this is a MEDIUM concern since the namespaces are already separated in code.
- **Effort**: medium (touches every map in resolution.rs and type_check.rs)

#### INFO: `resolve` returns `&'static str` — unsound-adjacent if interner is ever dropped

- **Category**: invariants
- **Description**: The global static interner is leaked (never dropped), so `&'static str` is technically valid for the program's lifetime. But if the interner pattern is ever changed to a scoped one, all `'static` references become dangling pointers. The lifetime `'static` is a lie — the references are only valid as long as the interner lives.
- **Recommendation**: Accept this as a conscious tradeoff (rustc does the same with `&'static str` from `Symbol::as_str()`). Document it explicitly. If the global is ever replaced with a session-local interner, change the return type to `&'_ str` with the interner's lifetime.
- **Effort**: none (documentation only)

#### INFO: No `intern` reverse check (is a string interned?)

- **Category**: best-practices
- **Description**: There's no `intern_check` function to query whether a string has been interned without inserting it. Not currently needed, but worth noting for future use (e.g., for keyword detection without pattern matching).
- **Recommendation**: Add when needed. Not actionable now.
- **Effort**: small

---

### Module 2: `lexer.rs` (406 lines)

#### LOW: String literals don't handle escape sequences (`\"`, `\n`, `\t`)

- **Category**: invariants
- **Description**: The string regex is `"[^"]*"`, which explicitly forbids any `"` character inside the string. An escaped quote `\"` causes the lexer to produce `Token::Error` because `[^"]` excludes `\` followed by `"`. Users cannot include quotes in strings. No escape sequences (`\n`, `\t`, `\\`) are processed either — they are passed through as literal backslash sequences.
- **Recommendation**: For MVP, document this limitation. When needed, switch to a callback-based logos extractor that processes escape sequences manually:
  ```rust
  #[regex(r#""[^"]*""#, |lex| {
      let s = lex.slice();
      let inner = &s[1..s.len()-1];
      // process escape sequences
      unescape(inner)
  })]
  ```
  Or define a more permissive regex and validate/post-process. This is LOW because a model railroad DSL may not need rich string escaping.
- **Effort**: medium

#### LOW: No hex/bin/octal integer literal support

- **Category**: data-structures
- **Description**: `Int(u64)` uses `[0-9]+` regex. `0xFF`, `0b1010`, `0o777` are not recognized. They will lex as `Int(0)` followed by `Ident("xFF")` etc., which will fail at parse time with confusing errors.
- **Recommendation**: Add alternative regex patterns or handle in the tokenization callback. Lowest priority for a railroad DSL.
- **Effort**: small

#### INFO: `pub type Span = Range<usize>` is unused (or ambiguous with `SimpleSpan`)

- **Category**: dead-code / data-structures
- **Description**: Line 11 defines `pub type Span = Range<usize>`, but the lexer returns `SimpleSpan` everywhere. `SimpleSpan` from chumsky also wraps `Range<usize>` internally. Having both types in the same module is confusing — a reader might think `Span` is the canonical type, but it's never used. The type alias is dead code.
- **Recommendation**: Remove the unused `Span` type alias. If `SimpleSpan` is the canonical span type, use it consistently. If a plain `Range<usize>` is desired for ariadne compatibility, confirm and remove `SimpleSpan` usage.
- **Effort**: small

#### INFO: `token_stream` closure is cryptic

- **Category**: best-practices
- **Description**: The `token_stream` function uses `.map((0..source.len()).into(), |(t, s): (_, _)| (t, s))` which takes a `Range<usize>` and converts it to a `SimpleSpan`. The `(0..source.len()).into()` creates the offset map. This is a common chumsky pattern but undocumented — a new contributor would struggle to understand why the full source range is the "offset" parameter.
- **Recommendation**: Add a brief comment explaining that the offset map tells chumsky that tokens are laid out linearly in the source, and `0..source.len()` means "all positions are valid offsets".
- **Effort**: small

#### INFO: Excellent test coverage — notable attention to edge cases

- **Category**: best-practices
- **Description**: 20 tests covering: all keywords, punctuation (including multichar operators `==`, `!=`, `<=`, `>=`, `=>`, `::`), literals, string literal borrowing, identifier borrowing, comments, whitespace, error tokens, spans, empty source, consecutive errors, adjacent operators without spaces, and the `Display` output. Particularly noteworthy: `test_ident_borrows_source` uses `std::ptr::eq` to verify zero-copy borrowing. This is thorough work.
- **Recommendation**: None. Keep this pattern.
- **Effort**: none

---

### Module 3: `ast.rs` (658 lines)

#### MEDIUM: Generic span type `S` is YAGNI — adds complexity without benefit

- **Category**: compiler-patterns
- **Description**: Every AST type (25+ types, enums, and structs) is generic over `S = SimpleSpan`. The comment says "downstream passes can swap in richer span types" — but **no downstream code anywhere in the codebase** instantiates any AST node with a span type other than `SimpleSpan`. The parser hardcodes `Span = SimpleSpan` in every function signature. Resolution and type checking use `SimpleSpan` exclusively. The generic adds:
  - 25+ type definitions with `S` parameter
  - Every parser function has `<S: Copy>` or equivalent bounds
  - Shrouded error messages (`Expr<'bump, S>` vs `Expr<'bump>`)

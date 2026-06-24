# Rail Compiler Architecture

## Workspace Structure

```
rail/
├── Cargo.toml          # Workspace root (members: rail-core, railc)
├── rail-core/          # Library crate — the compiler core
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs      # Module declarations (7 public modules)
│       ├── interner.rs # Global string interner
│       ├── lexer.rs    # Token definitions + lex function
│       ├── ast.rs      # AST type definitions
│       ├── parser/     # chumsky-based parser combinators (11 files)
│       ├── semantic/   # Name resolution + compilation orchestrator (3 files)
│       ├── pretty.rs   # AST pretty printer
│       └── unit.rs     # Placeholder (empty)
├── railc/              # Binary crate — CLI entry point (stub, not yet wired)
│   ├── Cargo.toml
│   └── src/
│       └── lib.rs      # Placeholder (stub)
└── Cargo.lock
```

## Compilation Pipeline

```
Source text (.rail file)
    │
    ▼
┌─────────────────┐
│   Lexer (logos)  │  lexer.rs — tokenize source into (Token, Span) pairs
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  Token Stream    │  lexer::token_stream — wraps lexer output as chumsky Input
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│  Parser (chumsky)│  parser/*.rs — recursive-descent combinator parsing
│                  │  into arena-allocated AST
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│ Name Resolution  │  semantic/resolution.rs — two-phase resolution
│  (Phase 1)       │  loads imported modules recursively
└────────┬────────┘
         │
         ▼
┌─────────────────┐
│ Name Resolution  │  semantic/resolution.rs — phase 2
│  (Phase 2)       │  walks AST, resolves names via rib stacks
└────────┬────────┘
         │
         ▼
┌──────────────────┐
│  CompileOutput    │  semantic/session.rs — bundles Program + resolutions
└──────────────────┘
         │
         ▼
    [future: type checking → codegen → EXRAIL output]
```

## rail-core — Module-by-Module Walkthrough

### `interner.rs` — Global String Interning

A single global `LazyLock<ThreadedRodeo>` (from the `lasso` crate) interns all identifiers and string literals. Returns `Spur` handles (u32-sized keys).

```rust
pub fn intern(s: &str) -> Spur;   // intern a string, return handle
pub fn resolve(spur: Spur) -> &'static str;  // resolve handle back to &str
```

**Key design decision**: Global singleton, not threaded through passes. This is simpler to use across the codebase but means interning persists for the process lifetime (fine for a compiler).

### `lexer.rs` — Tokenization

Uses the `logos` crate for zero-allocation lexing. The `Token<'src>` enum is annotated with `#[token("...")]` and `#[regex("...")]` attributes:

```rust
pub enum Token<'src> {
    // Keywords: Actor, Automation, Composite, Do, Else, False, Const, Let,
    //           New, Not, Proc, Start, Startup, For, If, Impl, Import,
    //           Layout, On, Or, And, Pin, Pub, State, True
    // Punctuation: { } ( ) , : = . => :: ; + - == != < > <= >=
    // Literals: Int(u64), String(&'src str)
    // Identifiers: Ident(&'src str)
    // Error: unrecognized character
}
```

Key functions:
- `lex(source)` — returns `impl Iterator<Item = (Token, SimpleSpan)>`
- `lex_to_vec(source)` — collects into `Vec`
- `token_stream(source)` — wraps into `chumsky::input::Stream` for the parser

**Error handling**: Unrecognized characters produce `Token::Error` instead of failing, so the lexer never panics.

### `ast.rs` — AST Type Definitions

All AST nodes are generic over a span type `S` (defaults to `chumsky::span::SimpleSpan`). Most nodes carry a `NodeId` assigned during parsing, enabling later passes to build side-tables keyed by node identity.

**Arena allocation**: All AST nodes are allocated into a `bumpalo::Bump` arena. Expressions use the "handle" pattern from rustc — `Expr` is a small `Copy` struct containing a `&'bump ExprKind<'bump, S>` pointer into the arena.

Key types:

```
Program
├── items: &[ProgramItem]
│   ├── ProgramItem::Proc(&ProcDef)       — [pub] proc name(params) [-> Ret] { body }
│   ├── ProgramItem::Composite(&CompositeDef)  — composite Name { fields items }
│   ├── ProgramItem::Import(&ImportDecl)  — import path or path::{Names}
│   ├── ProgramItem::Binding(&BindingDecl) — let name = const expr | new Type(...)
│   └── ProgramItem::Startup(&Block)      — startup { ... }

ProcDef      — { pub, name, params, ret_ty, body, span, id }
CompositeDef — { name, fields, items (proc | actor), span, id }
  CompositeField — { name: Ident, ty: Type, span }
  CompositeItem — Proc(&ProcDef) | Actor(&ActorDef)
    ActorDef — { states: &[ActorState], span }
      ActorState — { initial, name, transitions, span, id }
        ActorTransition — { target, condition?, action?, span }

BindingDecl — { name, value: BindingKind, span, id }
  BindingKind::Const(Expr)
  BindingKind::Init(InitExpr)  — new Type(args) or new Type { fields }
    InitExpr — { ty, kind: InitKind::Positional(args) | InitKind::Named(fields) }

Expr — { kind: &ExprKind, span, id }  (Copy handle)
  ExprKind::Lit(Literal)      — Int, Float, Bool, String
  ExprKind::Path(PathIdent)   — foo or foo::bar (name reference)
  ExprKind::Block(&Block)     — { stmts }
  ExprKind::Field { receiver, name }     — .field (postfix)
  ExprKind::Call { callee, args }        — ...(args) (postfix)
  ExprKind::MethodCall { callee, method, args } — .method(args) (postfix)
  ExprKind::Binary { lhs, rhs, op }      — binary ops
  ExprKind::Unary { op, expr }           — unary ops
  ExprKind::If { cond, then, else_ }     — if-expression
  ExprKind::Paren(inner)                 — (expr)

Block — { stmts: &[Stmt] }
  Stmt::Expr(Expr)
  Stmt::Block(&Block)
  Stmt::Binding { name: Ident, value: Expr, span }

Ident — { name: Spur, span, id: NodeId }

ImportDecl
  Wildcard { path, span }
  Selected { path, names: &[Spur] }
```

**Key design decisions**:
1. **Postfix operations are separate variants** (Field, Call, MethodCall). Name resolution skips them — they are deferred to type checking (matching rustc's approach).
2. **`Block` does not have its own `NodeId`** because blocks are not directly referenced in name resolution.
3. **`Expr` is Copy-sized** — a pointer + span + NodeId, freely passable without allocations.

### `parser/` — Parser Combinators (chumsky)

11 files, each handling one grammar production. All return `BoxedParser` types with the project-specific `Extra` state.

#### `parser/mod.rs` — Foundation

Defines the plumbing for chumsky-based parsing:

```rust
pub type Extra<'tok, 'src, 'bump> = extra::Full<Error<'tok, 'src>, ParseState<'bump>, ()>;
pub type BoxedParser<'tok, 'src, 'bump, I, O> = chumsky::Boxed<'tok, 'tok, I, O, Extra<..>>;
```

**`ParseState`** — custom chumsky state implementing `Inspector`:
- `arena: &'bump Bump` — bump allocator for AST nodes
- `id_gen: NodeIdGen` — monotonically increasing `NodeId` counter

The `Inspector` trait implementation has no-op `on_token`, `on_save`, `on_rewind` methods because chumsky needs them but we don't need special rewind logic (id generation is monotonic).

**`NodeId(pub u32)`** — stable unique ID for each AST node, assigned during parsing.
**`NodeIdGen`** — wraps `Cell<u32>` (chosen over `Arc<AtomicU32>` because parsing is single-threaded and `Cell` is `Clone` + cheaper).

#### `parser/expr.rs` — Expression Parsing

Expression parser uses **Pratt parsing** (operator precedence via chumsky's `pratt` feature):

- `literal_parser` — integers, `true`, `false`
- `ident_parser` — single identifier (used everywhere)
- `path_expr_parser` — `foo::bar::Baz` multi-segment path
- `atom_parser_inner` — literal | path | `(expr)` | `{ block }`
- `postfix_parser_inner` — atom followed by `.field`, `.method(args)`, or `(args)`
- `unary_parser_inner` — `not expr`, `-expr`
- `pratt_parser` — all of the above wired with operator precedence:

| Precedence | Operators | Associativity |
|-----------|-----------|---------------|
| 0 (lowest) | `or` | left |
| 1 | `and` | left |
| 2 | `==`, `!=`, `<`, `>`, `<=`, `>=` | left |
| 3 (highest) | `+`, `-` | left |

#### `parser/stmt.rs` — Statement & Block Parsing

`block_parser` handles `{ stmt1; stmt2; ... }` with three statement types:
- `let name = expr;` — let binding
- `{ ... }` — nested block
- `expr;` — expression statement

The statement parser uses `chumsky::recursive` because blocks can nest.

#### `parser/program.rs` — Top-Level Parser

`program_parser` combines all top-level items:
```
proc → Composite → import → let = const/new → startup { }
```

Uses `chumsky::choice` to try each item parser in order. Items are collected into `Program` via `repeated()`.

#### Other parser files:

| File | Parses |
|------|--------|
| `import.rs` | `import path` or `import path::{Name1, Name2}` |
| `proc.rs` | `[pub] proc name(params) [-> RetType] { body }` |
| `types.rs` | Type references: path-based type names; shared `path_ident_parser` |
| `composite.rs` | `composite Name { fields-and-items }` |
| `actor.rs` | `actor { states }` with conditional/unconditional transitions |
| `binding.rs` | `let name = const expr` or `let name = new Type(args)` |
| `startup.rs` | `startup { block }` |

### `semantic/resolution.rs` — Name Resolution

Architecture follows rustc's approach:

**Two-phase resolution:**
- **Phase 1**: Load all imported modules recursively. Parse each file, collect exports, store in `self.modules`. Detects circular imports via a `loading` HashSet.
- **Phase 2**: Walk the AST top-down, resolve every name reference to its definition.

**Per-namespace scope stacks (Ribs):**
- `type_ribs: Vec<Rib>` — type namespace (procs, composites, builtins)
- `value_ribs: Vec<Rib>` — value namespace (bindings, params, composite fields)
- `state_ribs: Vec<Rib>` — state namespace (actor state names)

A `Rib` is a single scope level: `HashMap<Spur, ResolvedDef>`. Name lookup walks from innermost to outermost, stopping at the first match. Shadowing is automatic.

**`ResolvedDef`** — what a name resolves to:

```rust
enum ResolvedDef {
    Proc(NodeId),
    Composite(NodeId),
    Binding(NodeId),
    Param(NodeId),
    CompositeField(NodeId),
    State(NodeId),
    Builtin,
}
```

**Output**: `HashMap<NodeId, ResolvedDef>` mapping every name-use `NodeId` to its definition. The type checker will later consume this.

**Module exports**: Composites are always exported. Only `pub proc` and all `let` bindings are exported. Imported names are partitioned by variant: procs/composites go into the type rib, bindings go into the value rib.

**Key types:**
- `Resolver` — main pass struct with rib stacks, module cache, resolution map, error list
- `ModuleData` — cached parsed program + its exports + export defs
- `ResolutionError` / `ResolutionErrorKind` — error variants (UnresolvedName, CircularImport, ModuleNotFound, ParseError, PrivateImport)
- `parse_file` — shared helper for reading and parsing `.rail` files from disk

### `semantic/session.rs` — Compilation Orchestrator

`Session::compile(source_dir, arena)` — the top-level entry point:

1. Parse `main.rail` from the source directory
2. Run `Resolver::resolve()` (both phases)
3. Convert resolution errors to strings
4. Return `CompileOutput { program, modules, resolutions }`

```rust
pub struct CompileOutput<'bump> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,
}
```

The session is deliberately stateless — it's essentially a namespace for the compile function.

### `pretty.rs` — AST Pretty Printer

Implements a `DisplayWith` trait (analogous to `Display` but with a `PrettyCtx` for indentation). A wrapper `Ast<'a, 'bump>(&'a Program<'bump>)` implements `Display` for convenient printing.

```rust
pub trait DisplayWith {
    type Ctx;
    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut Self::Ctx) -> fmt::Result;
}
```

`PrettyCtx` tracks indentation level and provides `nest()` for scope-based indentation.

### `unit.rs` — Placeholder

Empty file (2 blank lines). Likely reserved for a future unit/type representation.

## railc — CLI Crate

Currently a **stub** (`railc/src/lib.rs` contains a placeholder `add` function and a trivial test). Not yet wired to `rail-core`. Will eventually be the CLI binary that calls `Session::compile()` and produces output.

## Key Design Decisions

| Decision | Rationale | Code Location |
|----------|-----------|---------------|
| **Arena allocation** (bumpalo) | Zero-cost allocation, no individual deallocation, entire AST freed at once | `ast.rs` patterns, `ParseState.arena` |
| **NodeId assigned during parsing** | Later passes build side-tables (resolution maps, type annotations) without mutating the AST | `parser/mod.rs:NodeIdGen` |
| **Expr as Copy handle** | Thread expression references without allocations; follows rustc pattern | `ast.rs:49-53` |
| **Cell<u32> over Arc<AtomicU32> for IDs** | Parsing is single-threaded; Cell is Clone and cheaper | `parser/mod.rs:66-68` |
| **Postfix variants deferred from name resolution** | Field access, method calls, and function calls resolved during type checking with receiver type knowledge | `ast.rs:91-108`, `resolution.rs:544-576` |
| **Per-namespace ribs** | Types, values, and state names are separate namespaces — no clashes | `resolution.rs:132-137` |
| **Two-phase name resolution** | Phase 1 loads modules, phase 2 resolves — circular import detection and module caching | `resolution.rs:152-179` |
| **Global string interner** | Simpler than threading through all passes; lifetime is process-wide | `interner.rs` |
| **AST generic over span type** | Downstream passes can swap in richer span types (e.g., for diagnostics) | `ast.rs` type signatures |
| **chumsky parser combinators** | Recursive descent with ergonomic combinators, Pratt support, and custom state | All `parser/*.rs` files |
| **logos lexer** | Zero-allocation, token attributes on enum, automatic regex generation | `lexer.rs` |

## Grammar Overview (EBNF)

```
program          = { item } ;
item             = proc_def | composite_def | import_decl | binding_decl | startup_block ;

proc_def         = ["pub"] "proc" ident "(" [param { "," param }] ")" ["->" type] block ;
param            = ident ":" type ;

composite_def    = "composite" ident "{" { composite_field | composite_item } "}" ;
composite_field  = ident ":" type ;
composite_item   = proc_def | actor_def ;

actor_def        = "actor" "{" { state_entry } "}" ;
state_entry      = ["start"] "state" ident (uncond_trans | { cond_trans }) ;
uncond_trans     = "=>" ident ["do" expr] ;
cond_trans       = "on" expr "=>" ident ["do" expr] ;

import_decl      = "import" path_ident ["::" "{" ident { "," ident } "}"] ;
binding_decl     = "let" ident "=" ("const" expr | init_expr) ;
startup_block    = "startup" block ;

block            = "{" { stmt } "}" ;
stmt             = "let" ident "=" expr ";" | block | expr ";" ;

expr             = unary_expr { binary_op unary_expr } ;
unary_expr       = {"not" | "-"} postfix_expr ;
postfix_expr     = atom { "." ident ["(" [expr { "," expr }] ")"] | "(" [expr { "," expr }] ")" } ;
atom             = literal | path_ident | "(" expr ")" | block ;

literal          = int_literal | "true" | "false" ;
path_ident       = ident {"::" ident} ;
type             = path_ident ;

init_expr        = "new" type "(" [expr { "," expr }] ")" | "new" type "{" field_init { "," field_init } "}" ;
field_init       = ident ":" (ident | init_expr) ;
```

## Dependency Relationships

```
railc (lib.rs) ──[not yet wired]──┐
                                   │
rail-core (lib.rs) ────────────────┤
  ├── interner.rs                  │
  │     └── lasso (Spur)           │
  ├── lexer.rs                     │
  │     ├── logos                  │
  │     └── chumsky (Stream)       │
  ├── ast.rs                       │
  │     └── bumpalo                │
  ├── parser/                      │
  │     ├── chumsky (combinators)  │
  │     ├── bumpalo                │
  │     └── lasso (Spur)           │
  ├── semantic/                    │
  │     ├── resolution.rs          │
  │     │   ├── chumsky (Parser)   │
  │     │   ├── bumpalo            │
  │     │   ├── lasso (Spur)       │
  │     │   └── [parser/*.rs]      │
  │     └── session.rs             │
  │         └── resolution.rs      │
  ├── pretty.rs                    │
  │     └── [ast.rs + interner]    │
  └── unit.rs (empty)              │
```

## Future Architecture (Planned)

The module structure at `semantic/session.rs:4-8` describes the intended full pipeline:

```
parse → resolve → type-check → monomorphize → codegen
```

Currently only **parse** and **resolve** are implemented. The `ResolvedDef` enum and `CompileOutput::resolutions` map are designed to be consumed by a future type checker pass.

The eventual target output is **EXRAIL** (the scripting language for DCC-EX CommandStation model railroad controllers).

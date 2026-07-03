# Rail Language Reference

**Version:** MVP (Phase 1–14)
**Target:** DCC-EX EXRAIL for model railroad automation
**Evaluation:** Eager, by default

---

## 1. Overview

Rail is a domain-specific language for model railroad automation. Programs describe
track layouts, signals, sensors, turnouts, and the logic that connects them. The
compiler translates Rail source into EXRAIL — a C++-embedded DSL for the DCC-EX
CommandStation.

The compilation pipeline:

```
Source → Lexer → Parser → Name Resolution → Type Checking → MIR → (future: Codegen)
```

---

## 2. Lexical Structure

### 2.1 Tokens

The lexer (powered by `logos`) recognizes:

**Keywords:**
```
actor     automation  composite  const   do     else
false     for         if         impl    import  layout
let       new         not        on      or     and
pin       proc        pub        start   startup  state
true
```

**Punctuation:**
```
{  }  (  )  ,  :  =  .  =>  ::  +  -  ==  !=  <  >  <=  >=  ;
```

**Literals:**
- `[0-9]+` → integer (parsed as `u64`)
- `"[^"]*"` → string (borrowed from source, `&str`)

**Identifiers:** `[a-zA-Z_][a-zA-Z0-9_]*`

**Comments:** `//` to end of line (skipped by lexer)

**Whitespace:** spaces, tabs, newlines, form feeds (skipped)

**Error recovery:** Unrecognized characters produce `Token::Error` with span
rather than failing the lexer outright. The structured `LexError` type captures
the span and `LexErrorKind::InvalidCharacter` for use by downstream diagnostics.

### 2.2 Span Type

All AST nodes carry a `SimpleSpan` (`Range<usize>` into source text). This is
the span type used throughout the compiler for error reporting. Every error type
(`LexError`, `ResolutionError`, `TypeError`, `LowerError`, `CompileError`)
carries span information keyed to the originating source location.

---

## 3. Program Structure

### 3.1 File Structure

A `.rail` file is a module. Top-level items appear in any order.

```
Program    = { ProgramItem }
ProgramItem = ImportDecl | ProcDef | CompositeDef | BindingDecl | StartupBlock
```

```rail
import signals                            // import
import turnouts::{TurnoutPair, Gate}

let RED_PIN = const 22                    // binding (compile-time)
sig = Signal(22, 23, 24)                 // binding (device instance)
sensor = Sensor(A0)

proc flash(count: Int) -> () {            // proc definition
    loop {
        sig.green()
        delay(500)
        sig.red()
        delay(500)
    }
}

startup {                                  // startup block
    sig.green()
}
```

### 3.2 Naming

Names are interned via `lasso` (global string interner). Every identifier in
source produces an `Ident { name: Spur, span: SimpleSpan, id: NodeId }` with a
unique `NodeId` for side-table indexing.

Three separate namespaces are maintained during resolution:
- **Type namespace:** procs, composites, built-in types (Int, Bool, Float, String)
- **Value namespace:** let bindings, proc parameters, composite fields
- **State namespace:** actor state names (separate from values and types)

---

## 4. Declarations

### 4.1 Import

```
ImportDecl  = "import" PathIdent ["::{" Ident {"," Ident} "}"]
PathIdent   = Ident {"::" Ident}
```

```rail
import signals                          // wildcard: import all exports
import turnouts::{TurnoutPair, Gate}    // selective: import named items
```

Imports are resolved in two phases:
1. **Phase 1 (module loading):** All imported files are read, parsed, and cached.
   Circular imports are detected via a loading-set and reported as errors.
2. **Phase 2 (name merging):** Exported names from each module are copied into
   the importing module's ribs.

Only `pub` procs, all composites (always public), and all let bindings are
exported from a module. Items without `pub` are private.

### 4.2 Binding Declarations

```
BindingDecl = "let" Ident "=" BindingValue
BindingValue  = "const" Expr                           // compile-time constant
              | "new" Type "(" [Expr {"," Expr}] ")"    // device/composite init (positional)
              | "new" Type "{" FieldInit {"," FieldInit} "}"  // device/composite init (named)

FieldInit     = Ident ":" FieldValue
FieldValue    = Ident                                      // reference to existing binding
              | "new" Type "(" [Expr {"," Expr}] ")"       // inline init (positional only)
```

```rail
let RED = const 22            // compile-time constant
sig = Signal(22, 23, 24)     // device instance (positional)
tt = DccTurntable {          // device instance (named fields)
    id: 1,
    home_angle: 0,
    desc: "main table"
}
```

**Semantics:**
- `const` bindings are compile-time evaluated and must resolve to a constant value.
- `new` bindings instantiate a device or composite. The type must be a known
  composite or stdlib type.
- Named field initialization uses `FieldInit` where each field can be set by
  reference (`FieldValue::Ref(ident)`) or by inline construction
  (`FieldValue::Inline(init_expr)`).
- All binding declarations are module-level items only (no block-level `let` in
  the current grammar — block-level `let` is parsed by `stmt.rs` instead).

### 4.3 Proc Definition

```
ProcDef    = ["pub"] "proc" Ident "(" [Param {"," Param}] ")" ["->" Type] Block
Param      = Ident ":" Type
```

```rail
proc flash(count: Int) -> () {
    sig.green()
    delay(500)
}

pub proc get_status() -> Bool {
    sensor.active
}
```

**Semantics:**
- Procs are the primary control-flow construct. They are always defined at
  top-level or inside a composite.
- Parameters introduce names into the value namespace for the body scope.
- Return type is optional — omitting `-> Type` defaults to unit `()`.
- `pub` makes the proc visible to importing modules.
- The arrow `->` is lexed as two adjacent tokens: `-` then `>`.

### 4.4 Composite Definition

```
CompositeDef  = "composite" Ident "{" { CompositeField | CompositeItem } "}"
CompositeField = Ident ":" Type
CompositeItem  = ProcDef | ActorDef
```

```rail
composite Signal {
    red_pin: Int
    amber_pin: Int
    green_pin: Int

    proc set_red() -> () { RED(red_pin); }
    proc set_green() -> () { GREEN(green_pin); }

    actor {
        state Red => Green do { set_green(); }
        state Green => Red do { set_red(); }
    }
}
```

**Semantics:**
- Composites are user-defined types with named fields and member procs/actors.
- Fields are implicitly in scope for member procs and actors (no `self.` prefix).
- Fields can be annotated with `@allocated(kind: ...)` to specify pin allocation strategy.
- Composites are monomorphized at compile time — each instantiation produces
  separate inline expansion with unique pin/vpin assignments.

### 4.5 Actor Definition (State Machine)

```
ActorDef     = "actor" "{" { StateEntry } "}"
StateEntry   = ["start"] "state" Ident TransitionList
TransitionList = SingleUnconditional
               | MultiConditional  (must be 2+)

SingleUnconditional   = "=>" Ident ["do" Expr]
MultiConditional      = ConditionalTransition { ConditionalTransition }
ConditionalTransition = "on" Expr "=>" Ident ["do" Expr]
```

```rail
actor {
    start state Red => Green do { set_green(); }
    state Green => Red do { set_red(); }
}
```

**With conditional transitions:**
```rail
actor {
    start state Idle
    on sensor.active => Warning do { set_warning(); }
    on timeout(5000) => Idle do { clear_warning(); }

    state Warning
    on sensor.inactive => Idle do { clear_warning(); }
}
```

**Semantics:**
- Actors define event-driven state machines.
- Each state has exactly one unconditional transition (`=>`) OR two or more
  conditional transitions (`on expr =>`).
- `start` marks the initial state. Exactly one state must be marked `start`.
- The `do` action is optional on each transition.
- Transitions without explicit conditions fire immediately (unconditional).
- Conditional transitions evaluate the guard expression; the first true guard
  determines the target state.
- Actors CANNOT appear at top-level — they are only valid inside a composite.

### 4.6 Startup Block

```
StartupBlock = "startup" Block
```

```rail
startup {
    sig.green()
    turnout.throw()
}
```

**Semantics:**
- The startup block runs once at boot. It is represented as `ProgramItem::Startup(&Block)`.
- Startup blocks are top-level items, not wrapped in a separate struct.

---

## 5. Statements

### 5.1 Block Structure

```
Block  = "{" { Stmt } "}"
Stmt   = LetBinding | NestedBlock | ExprStmt
```

```rail
{
    let x = 42;
    {
        let y = x + 1;
    }
    x;
}
```

### 5.2 Let Binding (Block-Level)

```
LetBinding = "let" Ident "=" Expr ";"
```

Block-level `let` bindings introduce a new name in the innermost value scope.
They are distinct from module-level binding declarations (see §4.2) — block-level
`let` has no `const` or `new` forms.

### 5.3 Expression Statement

```
ExprStmt = Expr ";"
```

Any expression followed by `;` is a statement. The value is discarded.

### 5.4 Nested Block

A block nested inside another block introduces a new scope:

```rail
{
    let a = 1;
    {
        let b = 2;   // shadows nothing
    }
}
```

---

## 6. Expressions

### 6.1 Precedence Table

| Level | Associativity | Operators | Description |
|-------|---------------|-----------|-------------|
| 4 (highest) | — | `.ident`, `.ident(args)`, `(args)` | Postfix: field, method, call |
| 3 | right | `not` `-` | Unary |
| 2 | left | `+` `-` | Additive |
| 1 | left | `==` `!=` `<` `>` `<=` `>=` | Comparison |
| 0 (lowest) | left | `and` `or` | Logical |

### 6.2 Grammar

```
Expr          = OrExpr
OrExpr        = AndExpr { "or" AndExpr }
AndExpr       = ComparisonExpr { "and" ComparisonExpr }
ComparisonExpr = AddExpr { ("=="|"!="|"<"|">"|"<="|">=") AddExpr }
AddExpr       = UnaryExpr { ("+"|"-") UnaryExpr }
UnaryExpr     = {"not"|"-"} PostfixExpr
PostfixExpr   = Atom { "." Ident | "." Ident "(" Args ")" | "(" Args ")" }
Atom          = Literal | PathExpr | "(" Expr ")" | Block
Args          = [Expr {"," Expr}]
```

### 6.3 Literals

```
Literal  = Int | "true" | "false"
```

```rail
42          // Int(42)
0           // Int(0)
true        // Bool(true)
false       // Bool(false)
```

**Note:** The AST defines `Float(f64)`, `String(Spur)`, and `Unit` literal
variants, but the current grammar does not parse them. Only integer and boolean
literals are constructible.

### 6.4 Path Expressions

```
PathExpr  = Ident {"::" Ident}
```

```rail
x                    // single-segment path
foo::bar             // multi-segment path
Int                  // built-in type path
```

Paths are resolved during name resolution against the three namespace stacks
(type, value, state).

### 6.5 Block Expressions

Blocks can appear in expression position:

```rail
let x = { 42; };      // block evaluates to 42
```

The value of a block expression is the value of its last statement (if any),
otherwise unit.

### 6.6 Binary Operators

```rail
x + y           // Add
x - y           // Sub
x == y          // Eq
x != y          // Ne
x < y           // Lt
x > y           // Gt
x <= y          // Le
x >= y          // Ge
x and y         // And (logical)
x or y          // Or (logical)
```

**Semantics:**
- `and` and `or` are short-circuiting logical operators.
- Arithmetic operators `+` and `-` work on `Int` values.
- Comparison operators work on `Int` values and produce `Bool`.
- All binary operators are left-associative.

### 6.7 Unary Operators

```rail
not x           // Not (logical negation)
-x              // Neg (arithmetic negation)
```

Multiple unary operators can stack:

```rail
not not - - x       // double-negated, double-negated
```

### 6.8 Function and Method Calls

```rail
foo(42)             // function call
sig.green()         // method call
sig.red()           // method call (0 args)
turnout.throw()     // method call
delay(500)          // free function call
```

**Semantics:**
- Function calls resolve the callee name, then match arguments positionally.
- Method calls (`receiver.method(args)`) are NOT resolved during name resolution.
  They are deferred to type checking, which has the receiver's type for method
  lookup. The grammar only ensures the receiver is an expression and the
  method name is an identifier.
- Zero-argument calls are valid: `sig.green()`.

### 6.9 Field Access

```rail
sensor.active       // field access (in conditions only)
```

Field access is a postfix operation: `receiver.name`. The type checker
resolves field access based on the receiver type.

### 6.10 Parenthesized Expressions

```rail
(42)                // paren: evaluates to 42
(x + y) * z        // grouping
```

Parentheses are a zero-cost grouping construct.

---

## 7. Type System

### 7.1 Primitive Types

| Type | Description | Size |
|------|-------------|------|
| `Int` | Signed integer | 64-bit (compile-time) |
| `Float` | Floating point | 64-bit (declared, not parsable) |
| `Bool` | Boolean | `true` / `false` |
| `String` | String | Interned (declared, not parsable) |
| `Void`/`()` | Unit type | Zero size |

### 7.2 Composite Types

User-defined types via `composite` declarations (see §4.4). Composites bundle
named fields with member procs and actors.

### 7.3 Type Annotations

```
Type  = PathIdent
```

Types are simple paths — there are no generics, tuples, references, arrays, or
function types in the current grammar. A type path must have at least one segment.

### 7.4 Built-in Stdlib Types

The prelude automatically provides these types via embedded `.rail` files:

- **`Sensor(pin)`** — occupancy / block sensor
  - `is_active()` → Bool
  - `is_not_active()` → Bool
  - `latch_on(ms)` → ()
  - `latch_off(ms)` → ()
  - `wait_until_active()` → ()
  - `wait_until_inactive()` → ()

- **`Signal(red_pin, amber_pin, green_pin)`** — 3-aspect signal
  - `set_red()` → ()
  - `set_amber()` → ()
  - `set_green()` → ()
  - `is_red()` → Bool
  - `is_amber()` → Bool
  - `is_green()` → Bool

- **`PinTurnout(id, pin, desc)`** — solenoid turnout / point motor
  - `throw()` → ()
  - `close()` → ()

- **`Servo(pin, pos1, pos2, profile)`** — servo motor
  - `set(position)` → ()

- **`DccTurntable(id, home_angle, desc)`** — turntable
  - *(methods TBD)*

### 7.5 Intrinsic Functions (Compile-Time)

These `@intrinsic`-annotated procs are provided by the stdlib and map directly
to EXRAIL operations:

- `signal_red(pin)` / `signal_amber(pin)` / `signal_green(pin)`
- `sensor_active(pin)` / `sensor_not_active(pin)`
- `wait(ms)` — delay
- `pin_read(pin)` / `pin_write(pin, value)`

---

## 8. Namespaces and Scoping

### 8.1 Three Namespaces

Rail maintains three separate scope stacks (ribs), modelled after rustc's rib
pattern:

| Namespace | Contains | Lookup |
|-----------|----------|--------|
| **Type** | Procs, composites, built-in types | `Int`, `Bool`, `Float`, `String`, proc names, composite names |
| **Value** | Bindings, params, composite fields | `let` names, proc params, field names |
| **State** | Actor state names | State identifiers in transition targets |

### 8.2 Scope Rules

- **Module level:** Built-in types and all top-level item names are inserted into
  ribs. Imports merge names from other modules.
- **Proc body:** Parameters introduce a new value rib. The proc body block
  introduces another nested value rib.
- **Composite body:** Fields introduce a value rib. Member procs and actors
  see the fields and their own params.
- **Block scope:** Each `{ }` block introduces a new value rib. Inner names
  shadow outer ones.
- **Actor body:** States introduce a separate state rib. Transition targets
  (`=> target`) look up in the state namespace.
- **Shadowing:** Inner scope names shadow outer ones. There is no warning for
  shadowing.

### 8.3 Name Resolution Algorithm

1. **Phase 1 — Module loading:** Walk all imports recursively, parse files,
   detect cycles, collect exports.
2. **Phase 2 — Name resolution:** Walk the AST top-down for each module:
   a. Push module-level ribs (built-ins + top-level items).
   b. Pre-allocate typed IDs for all definitions (enables forward references).
   c. Walk each item, resolve names against rib stacks.

For expression paths, the resolver checks the value namespace first, then falls
back to the type namespace. This mirrors rustc's behavior where a path can
resolve to either a value or a type.

---

## 9. Error Handling

### 9.1 Error Types

Every compiler stage has a dedicated error type carrying span information:

| Stage | Error Type | Span |
|-------|------------|------|
| Lexer | `LexError { span, kind: LexErrorKind }` | Always present |
| Parser | Chumsky `Rich<Token>` → `ResolutionErrorKind::ParseError(msg, Option<SimpleSpan>)` | Preserved from chumsky |
| Name Resolution | `ResolutionError { kind, span }` | Always present (AST node span) |
| Type Checking | `TypeError { kind, span }` | Always present (AST/Expr span) |
| MIR Lowering | `LowerError { kind, span: Option<SimpleSpan> }` | Optional (HIR span) |

### 9.2 Error Collection

The compiler collects all errors from each stage rather than stopping at the
first error. `CompileError` returns `Vec<ResolutionError>` and
`Vec<TypeError>` respectively.

### 9.3 CLI Rendering

The `railc` binary renders diagnostics using `ariadne`, producing source
snippets with underlines and labels at the relevant span:

```
error: unresolved name `bar`
  ┌─ main.rail:1:15
  │
1 │ proc foo() { bar(); }
  │              ^^^
```

---

## 10. Intermediate Representations

### 10.1 AST (Abstract Syntax Tree)

Arena-allocated via `bumpalo`. Generic over span type `S = SimpleSpan`.
Each node carries `NodeId` for side-table indexing.

Key types: `Expr`, `Stmt`, `Block`, `ProcDef`, `CompositeDef`, `ActorDef`,
`ImportDecl`, `BindingDecl`, `Program`.

### 10.2 HIR (High-level Intermediate Representation)

Produced by the type checker. Owned, recursive representation with types
embedded inline. Each node carries a span:

```rust
pub struct HirExpr<'tcx> {
    pub kind: HirExprKind<'tcx>,
    pub ty: Ty<'tcx>,
    pub span: SimpleSpan,
}
```

### 10.3 MIR (Mid-level Intermediate Representation)

A CFG-based representation with blocks, instructions, and values. Produced by
`MirLower`. Supports optimization passes (constant folding, DCE).

---

## 11. Complete Grammar (EBNF)

```
(* ─── Top-Level ─── *)
Program       = { ProgramItem }
ProgramItem   = ImportDecl | ProcDef | CompositeDef | BindingDecl | StartupBlock

(* ─── Imports ─── *)
ImportDecl    = "import" PathIdent ["::{" Ident {"," Ident} "}"]

(* ─── Procedures ─── *)
ProcDef       = ["pub"] "proc" Ident "(" [Param {"," Param}] ")" ["->" Type] Block
Param         = Ident ":" Type

(* ─── Composites ─── *)
CompositeDef  = "composite" Ident "{" { CompositeField | CompositeItem } "}"
CompositeField = Ident ":" Type
CompositeItem  = ProcDef | ActorDef

(* ─── Actors ─── *)
ActorDef      = "actor" "{" { StateEntry } "}"
StateEntry    = ["start"] "state" Ident TransitionList
TransitionList = SingleUnconditional | MultiConditional
SingleUnconditional  = "=>" Ident ["do" Expr]
MultiConditional     = ConditionalTransition { ConditionalTransition }
ConditionalTransition = "on" Expr "=>" Ident ["do" Expr]

(* ─── Bindings ─── *)
BindingDecl   = "let" Ident "=" BindingValue
BindingValue  = "const" Expr
              | "new" Type "(" [Expr {"," Expr}] ")"
              | "new" Type "{" FieldInit {"," FieldInit} "}"
FieldInit     = Ident ":" FieldValue
FieldValue    = Ident | "new" Type "(" [Expr {"," Expr}] ")"

(* ─── Startup ─── *)
StartupBlock  = "startup" Block

(* ─── Statements ─── *)
Block         = "{" { Stmt } "}"
Stmt          = LetBinding | NestedBlock | ExprStmt
LetBinding    = "let" Ident "=" Expr ";"
NestedBlock   = "{" { Stmt } "}"
ExprStmt      = Expr ";"

(* ─── Expressions (precedence climbing) ─── *)
Expr          = OrExpr
OrExpr        = AndExpr { "or" AndExpr }
AndExpr       = ComparisonExpr { "and" ComparisonExpr }
ComparisonExpr = AddExpr { ("=="|"!="|"<"|">"|"<="|">=") AddExpr }
AddExpr       = UnaryExpr { ("+"|"-") UnaryExpr }
UnaryExpr     = {"not"|"-"} PostfixExpr
PostfixExpr   = Atom { "." Ident | "." Ident "(" Args ")" | "(" Args ")" }
Atom          = Literal | PathExpr | "(" Expr ")" | Block
Args          = [Expr {"," Expr}]

(* ─── Primitives ─── *)
Literal       = Int | "true" | "false"
PathExpr      = Ident {"::" Ident}
Type          = PathIdent
PathIdent     = Ident {"::" Ident}
Ident         = identifier matching [a-zA-Z_][a-zA-Z0-9_]*
Int           = digit matching [0-9]+
Comment       = "//" { any-character-except-newline }
```

---

## 12. MVP Scope and Deferred Features

### 12.1 In Scope (Implemented)

- [x] File-scope programs with `startup { }` block
- [x] Import declarations (wildcard and selective)
- [x] Procedure definitions with params and return types
- [x] Composite types with fields and member items
- [x] Actor state machines (unconditional + conditional transitions)
- [x] Device instantiation via `new Type(args)` (positional and named)
- [x] Let bindings (module-level `const` and block-level)
- [x] Expressions: literals, paths, binary/unary ops, calls, methods, field access
- [x] All error types carry spans
- [x] Multi-error pipeline (collect all errors per stage)
- [x] CLI rendering with ariadne source snippets
- [x] Embedded stdlib prelude (Sensor, Signal, PinTurnout, Servo)
- [x] Intrinsic function annotations

### 12.2 Deferred

- [ ] `if` / `else` expressions (tokens lexed, AST type declared, no parser combinator)
- [ ] Float literals (`Literal::Float` declared, no lexer regex)
- [ ] String literals in expressions (`Token::String` lexed, no parser combinator wired)
- [ ] `for` loops (keyword lexed, no parser)
- [ ] `automation` blocks (keyword lexed, no parser)
- [ ] `layout { }` container (keyword lexed, no parser)
- [ ] `pin` declarations (keyword lexed, no parser — pin allocation is via `@allocated` annotation)
- [ ] Nested composites
- [ ] Actor → EXRAIL codegen
- [ ] Inter-actor communication (bitmap flags)
- [ ] `loco` bindings for locomotive addressing
- [ ] Timer semantics (`on_timeout(ms)`)
- [ ] Multi-file error navigation (secondary locations)
- [ ] Warning infrastructure / lint levels
- [ ] Error codes (E0001-style)
- [ ] LSP/IDE output format (JSON diagnostics)
- [ ] EXRAIL codegen (MIR → EXRAIL text output)

---

## 13. Design Decisions

### D-01: Eager Evaluation
Rail evaluates eagerly by default. Lazy annotations (`lazy` keyword or `Lazy t`
type) can be added for deferred cases. This is the correct default for an
imperative language with mutation and effects (cf. Koka, Flix precedent).

### D-02: Three Namespaces
Separate type, value, and state namespaces prevent ambiguity between proc names,
variable names, and actor state names. This matches rustc's approach and avoids
the need for namespace-qualified references at use sites.

### D-03: Arena Allocation
All AST nodes are allocated in a bump arena (`bumpalo`). This eliminates
individual deallocation overhead and ensures cache-friendly allocation order.
The arena owns everything and drops it all at once when compilation finishes.

### D-04: Name Resolution via Ribs
Rustc-style rib stacks provide automatic shadowing, clear scoping rules, and
simple lookup (innermost-to-outermost). Three stacks handle the three namespaces.

### D-05: Spans on All Nodes
Every AST node, HIR node, and error type carries its source span. This enables
precise error messages with source-location underlines at every compiler stage.

### D-06: Multi-Error Pipeline
The compiler collects all errors from each stage rather than aborting on the
first error. Users see all problems in a single pass, reducing edit-compile
cycles.

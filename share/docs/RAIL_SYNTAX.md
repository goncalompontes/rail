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
proc      pub         start      startup  state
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

Imports are **not transitive**: importing a file exposes only that file's
own items, never anything the file itself imported. If `b.rail` does
`import c`, a third file importing `b` cannot reach `c` through it (no
`b::c::baz()`, even though `b` itself can call `c::baz()` directly) —
every consumer must import `c` directly to use it. Qualified access into a
**folder** import is the one exception and behaves differently by design:
`import sub` where `sub/` is a directory of `.rail` files lets a qualified
path descend through the folder's real subfiles/subfolders to arbitrary
depth (`sub::helper::bar()`, `sub::helper::deeper::bar()`, ...) — that's
navigating a filesystem structure, not re-exporting another module's
imports, so it isn't affected by the no-transitivity rule above.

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

### 4.7 Event Handler

```
EventHandlerDecl = "on" Expr Block
```

```rail
let s = new sensor {}
let t = new turnout {}

on s.is_active() {
    t.throw();
}
```

**Semantics:**
- Represented as `ProgramItem::EventHandler(&EventHandlerDecl)`, a top-level item (like `startup`), not nested inside a proc.
- `condition` is parsed as an arbitrary expression — the grammar doesn't restrict its shape. It must type-check to `Ty::Condition`, enforced at typecheck time rather than by the grammar (same mechanism `if`'s condition uses, but stricter: `if` also accepts `Bool`, an event handler's trigger does not).
- Concretely, `condition` must be exactly one of the six condition-returning device methods: `signal.is_red()`, `signal.is_green()`, `signal.is_amber()`, `turnout.is_closed()`, `turnout.is_thrown()`, or `sensor.is_active()`. This mirrors real EXRAIL: every `ON*` trigger macro (`ONRED`, `ONCLOSE`, `ONSENSOR`, etc.) is bound to one specific, fixed vpin/id — never a compound boolean expression — so the condition can't be an arbitrary `and`/`or` combination the way an `if` condition conceptually could be.
- Compiles to a real EXRAIL event handler: `ONRED`/`ONAMBER`/`ONGREEN`/`ONCLOSE`/`ONTHROW`/`ONSENSOR`, followed by the lowered body, followed by `DONE`.
- Multiple event handlers per file are legal (unlike `startup`, which is a compile error if duplicated).
- Time/clock/bitmap/block-enter/LCC-style triggers (the other 16 of EXRAIL's 22 `ON*` macros) have no Rail-level syntax yet — see `GAP_REGISTER.md`.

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

(* ─── Event Handler ─── *)
EventHandlerDecl = "on" Expr Block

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


---
## Grammar (from grammar.md)


# Rail Language Grammar Reference

> Extracted from `rail-core/src/` — July 2026.
> Sources: `lexer.rs` (tokens), `ast.rs` (AST), `parser/*.rs` (productions), `recode/` (semantic pipeline), `pretty/` (display format), stdlib `*.rail` files.

## 1. Lexical Structure

### 1.1 Comments

```
// single-line comment — everything until newline
```

Block comments (`/* */`) are **not** supported in the current lexer.

### 1.2 Whitespace

Whitespace is skipped: spaces, tabs (`\t`), newlines (`\n`), carriage returns (`\r`), form feeds (`\f`).

### 1.3 Identifiers

```
identifier ::= [a-zA-Z_][a-zA-Z0-9_]*
```

### 1.4 Literals

```
int_literal    ::= [0-9]+              → i64
string_literal ::= "[^"]*"              → &str (borrowed from source)
char_literal   ::= '[^'\\]'            → single printable ASCII character
bool_literal   ::= "true" | "false"
```

Note: Character literals only support single printable ASCII. No escape sequences (`\n`, `\t`, etc.) are supported in the current lexer.

### 1.5 Keywords (reserved)

```
actor        and          automation   composite    const
do           else         false        for          fork
if           impl         import       intrinsic    launch
layout       let          new          not          on
or           pin          proc         pub         route
send         start        state        startup      true
```

### 1.6 Punctuation / Operators

```
#            [            ]            {            }
(            )            ,            :            =
.            =>           ::           +            -
==           !=           <            >            <=
>=           ;            *
```

### 1.7 Token Table

| Token | Pattern | Description |
|-------|---------|-------------|
| `#[intrinsic(Name)]` | `#` `[` `intrinsic` `(` identifier `)` `]` | Attribute: marks proc as compiler intrinsic |
| `Int(n)` | `[0-9]+` | Integer literal → `i64` |
| `String(s)` | `"[^"]*"` | String literal → interned `Spur` |
| `Char(c)` | `'[^'\\]'` | Char literal → single ASCII char |
| `Ident(name)` | `[a-zA-Z_][a-zA-Z0-9_]*` | Identifier (keyword match attempted first) |

---

## 2. Complete EBNF Grammar

### 2.1 Program (Top Level)

```ebnf
program        ::= item*

item           ::= import_decl
                 | proc_def
                 | composite_def
                 | binding_decl
                 | route_def
                 | automation_def
                 | startup_block
```

### 2.2 Imports

```ebnf
import_decl    ::= "import" path_ident ("::" "*")?
                 | "import" path_ident "::" "{" ident ("," ident)* "}"

path_ident     ::= ident ("::" ident)*
```

Examples:
```
import signals
import turnouts::Turnout
import foo::bar::{A, B}
import foo::bar::*
```

### 2.3 Procedure Definitions

```ebnf
proc_def       ::= intrinsic_attr? visibility? "proc" ident "(" param_list? ")" ("->" type)? block

visibility     ::= "pub"
               (* absence means private *)

intrinsic_attr ::= "#" "[" "intrinsic" "(" ident ")" "]"

param_list     ::= param ("," param)*

param          ::= ident ":" type

type           ::= path_ident
```

Examples:
```
proc foo() { }

pub proc bar(x: Int, y: Bool) -> Bool { }

#[intrinsic(Throw)] pub proc throw(id: Int) { }
```

### 2.4 Composite Definitions

```ebnf
composite_def  ::= "composite" ident "{" composite_body "}"

composite_body ::= (composite_field | proc_def | actor_def)*

composite_field ::= ident ":" type
```

Composite fields are typed parameters. The body contains procedures and optional anonymous actor definitions.

Examples:
```
composite Turnout {
    id: Int
    pub proc throw(self: Turnout) { throw(self.id); }
    pub proc close(self: Turnout) { close(self.id); }
}

composite Crossing {
    signal: Signal
    pub proc open() { }
    actor { start state Idle => Active }
}
```

### 2.5 Actor Definitions (state machines)

```ebnf
actor_def      ::= "actor" "{" state_entry* "}"

state_entry    ::= "start"? "state" ident transition+

transition     ::= unconditional_transition
                 | conditional_transition

unconditional_transition  ::= "=>" ident ("do" expr)?

conditional_transition    ::= "on" expr "=>" ident ("do" expr)?

(* Note: a single state entry must have at least one transition.
   Unconditional and conditional transitions cannot be mixed in the same state.
   Multiple conditional transitions for the same state require at least 2. *)
```

Actor definitions only appear **inside** composite bodies. They are anonymous (no name on the `actor` keyword itself).

Examples:
```
actor {
    start state Idle => Active do { signal.red(); }
}

actor {
    state Idle
    on sensor::active => Warning
    on turnout::thrown => Active
}
```

### 2.6 Top-Level Bindings

```ebnf
binding_decl   ::= "let" ident "=" binding_value

binding_value  ::= "const" expr
                 | "new" type "(" expr ("," expr)* ")"
                 | "new" type "{" field_init ("," field_init)* "}"

field_init     ::= ident ":" field_value

field_value    ::= ident              (* reference to existing binding *)
                 | "new" type "(" expr ("," expr)* ")"
```

Examples:
```
let x = const 42
let s = new Sensor(pin)
let comp = new MyComposite { signal: sig, sensor: new Sensor(p2) }
```

### 2.7 Route Definitions

```ebnf
route_def      ::= "route" ident "=" string_literal block
```

Examples:
```
route main = "Main line route" { throw(t1); delay(500); close(t1); }
```

### 2.8 Automation Definitions

```ebnf
automation_def ::= "automation" ident "=" string_literal block
```

Examples:
```
automation shuttle = "Shuttle service" { fwd(loco); delay(5000); rev(loco); }
```

### 2.9 Startup Block

```ebnf
startup_block  ::= "startup" block
```

Examples:
```
startup { init_system(); }
```

### 2.10 Blocks

```ebnf
block          ::= "{" stmt* tail_expr? "}"

stmt           ::= expr ";"
                 | let_binding ";"
                 | launch_stmt ";"
                 | fork_stmt ";"
                 | send_stmt ";"
                 | block

let_binding    ::= "let" ident "=" expr

launch_stmt    ::= "launch" path_ident "(" expr ("," expr)* ")"

fork_stmt      ::= "fork" path_ident "(" expr ("," expr)* ")"

send_stmt      ::= "send" expr path_ident "(" expr ("," expr)* ")"

tail_expr      ::= expr       (* bare expression, no semicolon *)
```

Notes:
- `launch` spawns a proc as a concurrent task (new loco context).
- `fork` spawns a proc/route/automation sharing the current loco.
- `send` spawns with a specific loco expression.

### 2.11 Expressions

#### 2.11.1 Operator Precedence (lowest to highest)

| Level | Operators | Associativity | Description |
|-------|-----------|---------------|-------------|
| 0 | `or` | Left | Logical OR |
| 1 | `and` | Left | Logical AND |
| 2 | `==` `!=` `<` `>` `<=` `>=` | Left | Comparison |
| 3 | `+` `-` | Left | Addition/Subtraction |
| — | `not` `-` (unary) | — | Unary prefix |
| — | `.` method(args) `.` field | — | Postfix |
| — | `(args)` | — | Function call |

#### 2.11.2 Expression Productions

```ebnf
expr           ::= or_expr

(* Level 0: OR *)
or_expr        ::= and_expr ("or" and_expr)*

(* Level 1: AND *)
and_expr       ::= comparison_expr ("and" comparison_expr)*

(* Level 2: Comparisons *)
comparison_expr ::= additive_expr (compare_op additive_expr)*

compare_op     ::= "==" | "!=" | "<" | ">" | "<=" | ">="

(* Level 3: Addition/Subtraction *)
additive_expr  ::= unary_expr (add_op unary_expr)*

add_op         ::= "+" | "-"

(* Unary *)
unary_expr     ::= unary_op* postfix_expr

unary_op       ::= "not" | "-"

(* Postfix: function call, method call, field access *)
postfix_expr   ::= atom (postfix_op)*

postfix_op     ::= "." ident "(" expr ("," expr)* ")"   (* method call *)
                 | "." ident                              (* field access *)
                 | "(" expr ("," expr)* ")"               (* function call *)

(* Atomic expressions *)
atom           ::= literal
                 | path_ident
                 | "(" expr ")"
                 | block_expr

block_expr     ::= block     (* block in expression position *)

(* "if" expression *)
if_expr        ::= "if" expr block ("else" block)?

(* Note: `if`-`else` is parsed as an expression, usable in expression position *)
```

#### 2.11.3 Literals

```ebnf
literal        ::= int_literal
                 | bool_literal
                 | string_literal
                 | char_literal

int_literal    ::= [0-9]+
bool_literal   ::= "true" | "false"
string_literal ::= "\"" [^"\"]* "\""
char_literal   ::= "'" [^'\\] "'"
```

### 2.12 Types

```ebnf
type           ::= path_ident

(* Types are always named references — no struct/tuple/array/pointer types *)
```

Built-in types available from the prelude and stdlib:
- `Int` — integer
- `Bool` — boolean
- `String` — string
- `Float` — floating point
- `Char` — character
- User-defined composite types (e.g., `Turnout`, `Sensor`, `Signal`, `Loco`)
- Device types: `pin_turnout`, `dcc_turnout`, `servo_turnout`, `virtual_turnout`, `signal`, `dcc_signal`, `servo_signal`, `sensor`, `loco`, `roster`

---

## 3. Reserved Words

```
actor          keyword
and            keyword (binary operator)
automation     keyword
composite      keyword
const          keyword
do             keyword
else           keyword
false          keyword (bool literal)
for            keyword (unused in current grammar)
fork           keyword
if             keyword
impl           keyword (unused in current grammar)
import         keyword
intrinsic      keyword (attribute name)
launch         keyword
layout         keyword (unused in current grammar)
let            keyword
new            keyword
not            keyword (unary operator)
on             keyword (event handler trigger: `on <condition> { }`)
or             keyword (binary operator)
proc           keyword
pub            keyword
route          keyword
send           keyword
start          keyword
state          keyword
startup        keyword
true           keyword (bool literal)
```

---

## 4. Device Types (Built-in EXRAIL Mappings)

These are the device types known to the compiler. Their definitions appear in
`loco-core/src/semantic/env/builtins.rs`'s `DEVICE_TYPES` table.

`Pin`-typed fields are auto-allocated by the hardware config's board setup and
must be **omitted** from the constructor (`new sensor {}`, not
`new sensor { pin: 4 }`) — the compiler assigns a concrete VPIN during HW
allocation. All other fields must be supplied by the user.

| Device | Constructor Fields | Methods | EXRAIL Kind |
|--------|-------------------|---------|-------------|
| `turnout` | `pin: Pin` (auto) | `throw()`, `close()`, `is_closed()`, `is_thrown()` | PinTurnout |
| `servo_turnout` | `pin: Pin` (auto), `active: Int`, `inactive: Int`, `profile: String` | `throw()`, `close()`, `is_closed()`, `is_thrown()` | ServoTurnout |
| `dcc_turnout` | `addr: Int`, `subaddr: Int` | `throw()`, `close()`, `is_closed()`, `is_thrown()` | DccTurnout |
| `virtual_turnout` | *(none)* | `throw()`, `close()`, `is_closed()`, `is_thrown()` | VirtualTurnout |
| `signal` | `red_pin: Pin` (auto), `amber_pin: Pin` (auto), `green_pin: Pin` (auto) | `red()`, `green()`, `amber()`, `is_red()`, `is_green()`, `is_amber()`, `wait_red()`, `blink_red/amber/green(on_ms, off_ms)`, `fade_red/amber/green(value, ms)` | Signal |
| `dcc_signal` | `addr: Int`, `subaddr: Int` | `red()`, `green()`, `amber()`, `is_red()`, `is_green()`, `is_amber()` | DccSignal |
| `servo_signal` | `pin: Pin` (auto), `red: Int`, `amber: Int`, `green: Int` | `red()`, `green()`, `amber()`, `is_red()`, `is_green()`, `is_amber()` | ServoSignal |
| `sensor` | `pin: Pin` (auto) | `wait()`, `is_active()`, `at()`, `after(ms)`, `latch()`, `unlatch()`, `wait_gte(v)`, `wait_lt(v)`, `wait_timeout(ms)` | Sensor |
| `loco` | `addr: Int` | `forward(speed)`, `reverse(speed)`, `stop()`, `set_speed(speed)`, `function_on(n)`, `function_off(n)` | Loco |
| `roster` | *(none)* | *(none)* | Roster |
| `pin` | `pin: Pin` (auto) | `set()`, `reset()`, `blink(on_ms, off_ms)`, `fade(value, ms)`, `servo(position, profile, duration)`, `latch()`, `unlatch()` | (raw VPIN — no EXRAIL definition macro) |

Only `signal` gets `blink_*`/`fade_*`/`wait_red` (it has 3 real, separately
addressable pins); `dcc_signal`/`servo_signal` don't (no raw pin, or one
shared servo pin, respectively). `signal`'s `blink_*`/`fade_*` bypass the
`SIGNAL` macro's own red/amber/green semantics and drive the underlying
pin directly with `BLINK`/`FADE`. `pin`'s `latch()`/`unlatch()` resolve to
the exact same operation as `sensor`'s — useful for route-alternation
patterns that don't need a real sensor (`let gate = new pin {}; gate.latch();`).

**Free (non-device) functions**, callable anywhere without a receiver:
`delay(ms)` → `DELAY(ms)`, `delay_mins(mins)` → `DELAYMINS(mins)`,
`delay_random(min_ms, max_ms)` → `DELAYRANDOM(min_ms, max_ms)`,
`poweron()` → `POWERON`, `poweroff()` → `POWEROFF`, `join()` → `JOIN`,
`unjoin()` → `UNJOIN`, `read_loco()` → `READ_LOCO`, `print(msg)` →
`PRINT("msg")`, `serial(msg)` → `SERIAL("msg")`, `set_loco(addr)` →
`SETLOCO(addr)` (changes which loco `loco`'s ambient commands, below,
address from that point on).

## 4.1 The implicit `loco` binding

Every `proc`/`route`/`automation`/`startup`/`on` body has a name `loco`
implicitly in scope — no declaration needed — referring to whatever loco
is currently "current" for that task (set by `SETLOCO`/`set_loco`, or by
however the task was started, e.g. `SENDLOCO`). It supports the same 6
methods as a real `loco` device, but lowers to the real *ambient* EXRAIL
commands (no explicit cab address) rather than the *explicit*-cab form a
real declared device gets:

```rail
route drive = "Drive" {
    loco.forward(80);      // FWD(80)     — not XFWD(id, 80)
    loco.function_on(3);   // FON(3)      — not XFON(id, 3)
    loco.stop();           // STOP        — allowed here; see below
    loco.set_speed(50);    // SPEED(50)   — allowed here; see below
}
```

A real, explicitly declared device (`let l = new loco { addr: 5 }`) still
works exactly as documented above (`l.forward(80)` → `XFWD(5, 80)`) — `loco`
and a declared device are different things, and a `let loco = new loco { .. }`
inside a body legitimately shadows the ambient binding for that scope,
exactly like ordinary variable shadowing.

`loco.stop()`/`loco.set_speed(n)` are only supported on the **ambient**
`loco` — they remain a compile error on an explicitly declared device,
since EXRAIL has no explicit-cab form for stop/speed (no `XSTOP`/`XSPEED`)
and the only alternative (`SETLOCO`+bare `STOP`/`SPEED`) would clobber
another concurrently-running task's current loco. On the ambient binding
this concern doesn't apply — it's the task safely acting on its own
current loco, which is exactly the real, intended use of bare `STOP`/`SPEED`.

`profile` (on `servo_turnout`/`servo_signal`) must be one of `"instant"`,
`"fast"`, `"medium"`, `"slow"`, or `"bounce"` (case-insensitive), matching
EXRAIL's servo movement profiles.

```rail
let t1 = new turnout {}                                              // PIN_TURNOUT
let t2 = new servo_turnout { active: 100, inactive: 40, profile: "medium" }  // SERVO_TURNOUT
let t3 = new dcc_turnout { addr: 25, subaddr: 0 }                     // TURNOUT (DCC address form)
let t4 = new virtual_turnout {}                                       // TURNOUT with no physical output

let s1 = new signal {}                                                // SIGNAL
let s2 = new dcc_signal { addr: 25, subaddr: 0 }                      // DCC_SIGNAL
let s3 = new servo_signal { red: 100, amber: 90, green: 80 }          // SERVO_SIGNAL
```

---

## 5. Example Programs

### Minimal

```rail
proc main() { }
```

### Stdlib — Turnout

```rail
composite Turnout {
    id: Int
    pub proc throw(self: Turnout) { throw(self.id); }
    pub proc close(self: Turnout) { close(self.id); }
}
```

### Stdlib — Prelude (intrinsic wrappers)

```rail
#[intrinsic(Throw)] pub proc throw(id: Int) { }
#[intrinsic(Close)] pub proc close(id: Int) { }
#[intrinsic(Toggle)] pub proc toggle(id: Int) { }
#[intrinsic(Fwd)] pub proc fwd(id: Int) { }
#[intrinsic(Rev)] pub proc rev(id: Int) { }
#[intrinsic(Speed)] pub proc speed(id: Int, value: Int) { }
#[intrinsic(Red)] pub proc red(id: Int) { }
#[intrinsic(Green)] pub proc green(id: Int) { }
#[intrinsic(Amber)] pub proc amber(id: Int) { }
#[intrinsic(Set)] pub proc set(id: Int) { }
#[intrinsic(Reset)] pub proc reset(id: Int) { }
#[intrinsic(Delay)] pub proc delay(ms: Int) { }
#[intrinsic(Wait)] pub proc wait(id: Int) { }
```

### Full Composite with Actor

```rail
composite LevelCrossing {
    signal: Signal
    gate: Servo
    sensor_in: Sensor
    sensor_out: Sensor

    actor {
        start state Idle
        on sensor_in.active => Warning do {
            signal.red()
            gate.set(90)
        }

        state Warning
        on sensor_out.active => Idle do {
            gate.set(0)
            signal.green()
        }
    }
}
```

### Top-level Bindings and Startup

```rail
let main_signal = new Signal(red_pin, amber_pin, green_pin)
let entry_sensor = new Sensor(sensor_pin)

startup {
    main_signal.green()
    let count = const 0
    launch monitor()
}
```

---

## 6. Grammar Construction Notes (for tree-sitter)

### 6.1 Key Ambiguities / Design Decisions

1. **`ident` vs keyword**: All keywords are reserved. Identifiers that match keyword strings are rejected at the lexer level.

2. **Field access vs method call**: Both start with `. ident`, but method call continues with `(`. The parser uses `and_is(just(Token::LeftParen)).not()` lookahead to disambiguate.

3. **Actor transition ambiguity**: A state entry cannot mix unconditional (`=> Target`) and conditional (`on expr => Target`) transitions. Multiple conditional transitions require at least 2. The parser enforces this via choice composition.

4. **`if` expressions**: `if` without `else` produces `Unit` when the condition is false, matching Rust semantics.

5. **Block tail**: A block `{ stmts; tail }` evaluates to `tail` if present, else `Unit`. The tail is a bare expression without trailing semicolon.

6. **Top-level vs block-level `let`**: `let` bindings at the top level use `const` or `new` syntax (`let x = const 42`), while block-level `let` bindings use simple expression syntax (`let x = 42;`). These are different AST nodes in the current implementation.

7. **`intrinsic` attribute**: The `#[intrinsic(Name)]` attribute is parsed as part of proc definitions, not as a general attribute system.

### 6.2 Structural Keywords vs Identifiers

The following grammar tokens are contextual — they look like identifiers but are parsed differently in specific positions:
- `state` — keyword only within actor definitions; cannot be used as ident
- `start` — keyword only before `state`; cannot be used as ident
- `on` — keyword only within actor state transitions; cannot be used as ident
- `do` — keyword only after `=> Target` in transitions; cannot be used as ident

### 6.3 SEMICOLON Rules

- Statement-level semicolons: **required** for `expr;`, `let x = expr;`, `launch foo();`, `fork bar();`, `send loco call();`
- Block semicolons: **absent** for the tail expression
- Top-level items: **no semicolons** — items are separated by whitespace/newlines
- Import: no semicolon
- Proc def: no semicolon after body
- Composite def: no semicolon after body
- Route/automation def: no semicolon after body
- Binding decl (top-level): no semicolon

### 6.4 Operator Precedence Summary for tree-sitter

```
or:      left(0)
and:     left(1)
== != < > <= >=: left(2)
+ -:     left(3)
(prefix) not, -
(postfix) .method(), .field, ()
```

---

## 7. Grammar Diff: Current vs `semantics_original_exact.md`

The semantic document describes an **older** design that differs from the current implementation:

| Feature | Old Design | Current Implementation |
|---------|-----------|----------------------|
| Program root | `layout MyLayout { ... }` | Flat file: `program ::= item*` |
| Pin declarations | `pin name = 22` | Removed — pins in `new Device(pin)` only; the `pin` keyword itself was removed from the lexer (2026-07-22), having been dead since this design changed |
| `fn` keyword | `fn flash(...)` | `proc flash(...)` |
| `var` + while loops | `var i = 0; while (i < n)` | Removed — `let` bindings only, no `while` |
| `impl` blocks | `impl CrossingGate { fn ... }` | Parsable but unused |
| `for loco(...)` | Actor binding clause | Removed from current grammar |
| `on_timeout(ms)` | State timeout | Removed from current grammar |
| `and`/`or` | Logical operators | Parsed as binary operators |
| `#intrinsic` | Not mentioned | Added: `#[intrinsic(Name)]` |
| Composites with `layout` | Nested in `layout` | Standalone top-level items |
| Type syntax | Simple names | `path_ident` (qualified) |
```

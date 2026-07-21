# Rail Language

**File:** `share/docs/RAIL_SYNTAX.md` (full 1365-line reference)

Rail is a domain-specific language for model railroad automation. Programs describe track layouts, signals, sensors, turnouts, and the control logic connecting them. The compiler translates Rail source into [[EXRAIL]] C++ headers for the DCC-EX CommandStation.

## Evaluation Strategy

Rail is **eagerly evaluated** by default. This is the correct default for an imperative language with mutation and effects (cf. Koka, Flix precedent).

## Lexical Structure

### Keywords (see `share/docs/RAIL_SYNTAX.md` and `share/docs/RAIL_LANGUAGE.md` for full, authoritative lists — counts differ by whether reserved-but-unused tokens are included)
```
actor automation bool char composite const else false float fork
if import init int launch loop proc public route send sensor
signal startup string transit true turnout unit
```

**Note:** `for`, `impl`, `layout`, and `pin` are lexed as keywords but have no parser production — they are reserved but currently inert. `init` is a keyword in the lexer but used as a method name on some device types, which may conflict. See [[KnownIssues]].

### Identifiers
`[a-zA-Z_][a-zA-Z0-9_]*` (up to 64 chars, supports Unicode letters)

### Operators and Punctuation
```
+ - * / % = == ! != < > <= >= => . , : ; ( ) { } [ ] | &
```

### Comments
`//` to end of line. Block comments (`/* */`) are **not** supported.

### Literals
| Kind | Examples | Notes |
|---|---|---|
| Integer | `42`, `0` | Parsed as `i64` |
| Float | `3.14`, `-0.5` | Defined in [[AST]], not currently parsable |
| Bool | `true`, `false` | |
| String | `"hello"` | Interned via lasso |
| Char | `'x'` | Single printable ASCII only |

## Program Structure

A `.rail` file is a **module**. Top-level items appear in any order:

```
Program    = { ProgramItem }
ProgramItem = ImportDecl | ProcDef | CompositeDef | BindingDecl | StartupBlock
```

```rail
import signals
import turnouts::{TurnoutPair, Gate}

let RED_PIN = const 22
sig = new signal {}
sensor = new sensor {}

pub proc flash(count: Int) -> () {
    if sig.is_red() {
        sig.green()
    } else {
        sig.red()
    }
}

startup {
    sig.green()
}
```

## Three Namespaces

Rail maintains three separate scope stacks ([[RibStack|ribs]]), modelled after rustc:

| Namespace | Contains | Example Lookup |
|---|---|---|
| **Type** | Procs, composites, built-in types | `Int`, `Bool`, `turnout`, composite names |
| **Value** | Bindings, params, fields | `let` names, proc params, field names |
| **State** | Actor state names | State identifiers in `=> target` transitions |

## Declarations

### Binding Declarations
```rail
let RED = const 22                    // Compile-time constant
sig = new signal {}                   // Device instantiation (named fields)
sig = new signal(pin: 22)             // Device instantiation (positional)
```

- `const` bindings are evaluated at compile time
- `new` bindings instantiate a device or composite

### Proc Definitions
```rail
pub proc flash(count: Int) -> () {
    sig.green()
    delay(500)
    sig.red()
}
```
- `pub` makes the proc visible to importing modules
- Return type defaults to `()` (unit) if omitted
- Procs are the primary control-flow construct

### Composite Definitions
```rail
composite SignalPair {
    red_pin: Int
    green_pin: Int

    proc set_red() -> () { RED(red_pin); }
    proc set_green() -> () { GREEN(green_pin); }
}
```
- User-defined types with named fields and member procs
- Fields are implicitly in scope for member procs (no `self.` prefix)
- Composites are monomorphized at compile time

### Actor Definitions (State Machines)
```rail
actor {
    start state Red => Green do { set_green(); }
    state Green => Red do { set_red(); }
}
```
- Actors define event-driven state machines inside composites
- States have unconditional (`=>`) or conditional (`on expr =>`) transitions
- Exactly one `start` state is required
- **Parsed but never type-checked, resolved, or lowered** — actors silently compile to nothing. Type errors inside actor bodies are never detected. See [[KnownIssues]].

### Startup Block
```rail
startup {
    sig.green()
}
```
Runs once at boot. Lowered to `SEQUENCE(0)` in EXRAIL.

## Statements

```
Stmt = "let" Ident "=" Expr ";"      // Let binding
     | "{" { Stmt } "}"              // Nested block
     | Expr ";"                      // Expression statement
     | "launch" Expr ";"             // Fire-and-forget
     | "fork" Expr ";"               // Fork with loco copy
     | "send" Expr Expr ";"          // Send loco to proc
```

## Expressions

### Precedence (highest to lowest)

| Level | Assoc | Operators |
|---|---|---|
| 4 | — | `.ident`, `.ident(args)`, `(args)` |
| 3 | right | `not`, `-` |
| 2 | left | `+`, `-` |
| 1 | left | `==`, `!=`, `<`, `>`, `<=`, `>=` |
| 0 | left | `and`, `or` |

### Binary Operators
`+`, `-`, `==`, `!=`, `<`, `>`, `<=`, `>=`, `and` (short-circuit), `or` (short-circuit)

### Unary Operators
`not` (logical negation), `-` (arithmetic negation)

### Function and Method Calls
```rail
foo(42)             // function call
sig.green()         // method call (0 args)
turnout.throw()     // method call
delay(500)          // free function call
```

Method calls are **not** resolved during name resolution — they are deferred to [[TypeChecker|type checking]], which has the receiver's type for method lookup.

### Field Access
```rail
sensor.active       // field access (conditions only)
```

### If Expressions
```rail
if cond { then_block } else { else_block }
```

## Type System

### Primitive Types
| Type | Description | Notes |
|---|---|---|
| `Int` | Signed 64-bit integer | Full support |
| `Float` | 64-bit float | Defined, not parsable |
| `Bool` | Boolean | `true`/`false` |
| `String` | Interned string | Defined, not parsable |
| `Char` | Single character | Defined, not parsable |
| `Pin` | Hardware pin reference | Used in device fields |
| `Condition` | Boolean condition from device predicates | Result of `is_red()`, `is_closed()`, etc. Cannot be combined with `and`/`or` — only usable bare in `if` position |
| `Unit` | Unit/void | `()` |

### Device Types (Built-In)

See [[NameResolution#Built-in Device Types]] for the full table: `turnout`, `signal`, `sensor`, `loco`, `roster`. An **implicit unnamed loco** (`DeviceKind::ImplicitLoco`) is also injected into every proc body as a synthetic binding (type `Ty::Unit` — see [[KnownIssues]]).

### Composite Types
User-defined via `composite` declarations. Bundle named fields with methods and actors.

## Imports

```rail
import signals                                    // wildcard
import turnouts::{TurnoutPair, Gate}               // selective
```

Only `pub` procs, all composites (always public), and all let bindings are exported. Circular imports are detected and reported.

## Complete EBNF Grammar

The full grammar is defined in `share/docs/RAIL_SYNTAX.md` (lines 659–721). The EBNF covers:

```
Program → { ProgramItem }
ProgramItem → ImportDecl | ProcDef | CompositeDef | BindingDecl | StartupBlock
ImportDecl → "import" PathIdent ["::{" Ident {"," Ident} "}"]
ProcDef → ["pub"] "proc" Ident "(" [Param {"," Param}] ")" ["->" Type] Block
Param → Ident ":" Type
CompositeDef → "composite" Ident "{" { CompositeField | CompositeItem } "}"
BindingDecl → "let" Ident "=" ("const" Expr | "new" Type "...")
Block → "{" { Stmt } "}"
Stmt → LetBinding | NestedBlock | ExprStmt
Expr → OrExpr | AndExpr | ComparisonExpr | ...
Atom → Literal | PathExpr | "(" Expr ")" | Block
```

## Deferred Language Features

See [[FutureWork#Language Features]] for features not yet implemented: `for` loops, `automation` blocks, `layout` containers, pin declarations, string/float/char literals, actor code generation (actors parse but are never lowered).

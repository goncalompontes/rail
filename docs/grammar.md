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
on             keyword
or             keyword (binary operator)
pin            keyword (unused in current grammar)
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

These are the device types known to the compiler. Their definitions appear in `rail-core/src/recode/env.rs`.

| Device | Constructor Fields | Methods | EXRAIL Kind |
|--------|-------------------|---------|-------------|
| `pin_turnout` | `pin: Int` | `throw()`, `close()` | PinTurnout |
| `dcc_turnout` | `addr: Int`, `subaddr: Int` | `throw()`, `close()` | DccTurnout |
| `servo_turnout` | `pin: Int`, `active: Int`, `inactive: Int`, `profile: String` | `throw()`, `close()` | ServoTurnout |
| `virtual_turnout` | *(none)* | `throw()`, `close()` | VirtualTurnout |
| `signal` | `red: Int`, `amber: Int`, `green: Int` | `red()`, `green()`, `amber()` | Signal |
| `dcc_signal` | `addr: Int`, `subaddr: Int` | `red()`, `green()`, `amber()` | DccSignal |
| `servo_signal` | `pin: Int`, `red: Int`, `amber: Int`, `green: Int` | `red()`, `green()`, `amber()` | ServoSignal |
| `sensor` | `pin: Int` | `wait()` | Sensor |
| `loco` | `addr: Int` | `forward(speed)`, `reverse(speed)`, `stop()`, `set_speed(speed)`, `function_on(n)`, `function_off(n)` | Loco |
| `roster` | `id: Int`, `name: String`, `func_map: String` | *(none)* | Roster |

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
| Pin declarations | `pin name = 22` | Removed — pins in `new Device(pin)` only |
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

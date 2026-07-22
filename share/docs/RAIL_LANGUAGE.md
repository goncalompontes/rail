# The Rail Language: A Compiler-Grounded Reference

**Status:** derived directly from source as of the `cleanup` branch (2026-07-21).
Every claim below was checked against the implementation listed in parentheses.
Where the implementation's behavior is ambiguous, incomplete, or contradicts an
existing doc/comment, this is called out explicitly rather than papered over —
this document exists partly as prep material for a subsequent bug-hunting pass,
so precision beats smoothness.

This is a sibling document to `RAIL_SYNTAX.md` (syntax-focused, some content is
stale — see notes inline) and `CLAUDE.md` (short architecture overview). This
document goes deeper: semantics, type system internals, and the exact shape of
every compiler-internal data structure that crosses a pipeline boundary.

---

## 1. Overview & Design Goals

Rail is a from-scratch DSL, not a superset or wrapper of anything else. It
compiles to **EXRAIL**, the C++-embedded automation macro language built into
DCC-EX CommandStation firmware, emitting a `myAutomation.h` header. EXRAIL is
the *target*; Rail is the *source language* and has its own grammar, name
resolution, and static type system that have no EXRAIL equivalent — EXRAIL
itself is untyped C++ macros.

Design intent, as evidenced by the code (not stated in any manifesto found in
the repo):

- **Hide hardware plumbing from the user.** Devices (`turnout`, `signal`,
  `sensor`, `loco`) are declared without pin numbers; a dedicated allocation
  pass (`optimizer/passes/allocate.rs`) assigns concrete VPINs from a
  `HardwareConfig` (TOML) after HIR construction. See §6.4.
- **Small, closed expression language.** No user-defined generics, no loops,
  no arrays/collections, no floating local type inference beyond
  literal/operator synthesis. Control flow is limited to `if`/`else` plus
  concurrency statements (`launch`/`fork`/`send`).
- **Two first-class "callable with a description" kinds** beyond plain
  `proc`: `route` and `automation`, which map to EXRAIL's `ROUTE`/`AUTOMATION`
  macros (used for WiThrottle-visible automation entry points).
- **State machines (`actor`) as a distinct declaration form** nested inside
  `composite` bodies, modeling EXRAIL's own state/transition idiom.
- **Everything is eager and straight-line.** The whole pipeline
  (`Session::compile`, `loco-core/src/compile.rs`) is a single non-incremental
  pass: parse → resolve → typecheck → build HIR → allocate hardware →
  optimize → lower → render. There is no query system, no caching across
  compiles, no incremental recompilation.

Rail is a bachelor's thesis project; the implementation is deliberately small
in scope, and several EXRAIL features have no Rail syntax yet (tracked in
`GAP_REGISTER.md`, summarized in §7).

---

## 2. Lexical Structure & Syntax

Grounded in `parser/lexer.rs`, `parser/ast.rs`, and every file under
`parser/combinator/`.

### 2.1 Tokens (`parser/lexer.rs`, logos-based)

Keywords actually recognized by the lexer (this is the authoritative list —
`RAIL_SYNTAX.md`'s keyword table is **stale**: it omits `fork`, `send`,
`intrinsic`, `launch`, `pin`, `route`, and lists `layout` even though nothing
in the parser currently consumes a `layout` block):

```
actor  automation  composite  do  else  false  const  let  new  not
proc  start  startup  for  fork  if  impl  import  layout  on  or  and
pin  pub  route  send  state  intrinsic  launch  true
```

Note: `for`, `impl`, and `layout` are lexed keywords with **no parser
production** referencing them anywhere in `combinator/*` — they are reserved
but currently inert (verified by grep; no `Token::For`, `Token::Impl`, or
`Token::Layout` appears in any combinator file). This suggests planned-but-
unimplemented syntax (loops? impl blocks? explicit layout wrapper?) — flag for
review, since a reserved-but-dead keyword can silently swallow a user
identifier.

Punctuation: `# [ ] { } ( ) , : = . => :: ; + - == != < > <= >= *`
(`Star` (`*`) is only used for `import path::*` wildcard imports.)

Literals:
- `Int(u64)` — `[0-9]+`, lexed as unsigned but stored as `i64` in
  `ast::Literal::Int` (see §2.2 note on width).
- `String(&str)` — `"[^"]*"` (no escape sequences supported at all — a
  backslash or embedded quote cannot appear in a string literal).
- `Char(char)` — `'[^'\\]'`, single ASCII/byte character only (explicitly
  excludes `\`, so `'\''`/`'\\'` are unlexable).
- `Ident(&str)` — `[a-zA-Z_][a-zA-Z0-9_]*`.

Comments: `//` to end of line. No block comments.

Unrecognized characters lex to `Token::Error` rather than aborting the lexer
(`lex()` is infallible); `lex_with_errors()` is a separate entry point that
turns those into a `Vec<LexError>` — the primary parser path (`lex()` /
`token_stream()`) does **not** call the error-checked variant, so a stray
invalid character surfaces only as a downstream parse error, not a dedicated
lex diagnostic, unless a caller explicitly opts into `lex_with_errors`.

### 2.2 Literal representation note (bug-hunting signal)

`ast::Literal::Int` is `i64`, but the lexer token is `Token::Int(u64)` and the
literal parser does `n as i64` with `#[allow(clippy::cast_possible_wrap)]`
(`parser/combinator/expr.rs`). A source literal larger than `i64::MAX` (e.g.
`9223372036854775808`) will silently wrap to a negative value rather than
erroring. Untested edge case — worth a review item.

### 2.3 Grammar, EBNF-style (derived from `combinator/*.rs`)

```
Program        ::= ProgramItem*
ProgramItem    ::= ImportDecl | ProcDef | CompositeDef | BindingDecl
                  | RouteDef | AutomationDef | StartupBlock

ImportDecl     ::= "import" Path ( "::" "*" | "::" "{" Ident ("," Ident)* "}" )?
                    -- no trailer => Wildcard import (same as explicit "::*")

ProcDef        ::= Attr? "pub"? "proc" Ident "(" ParamList? ")" ReturnTy? Block
Attr           ::= "#" "[" "intrinsic" "(" Ident ")" "]"
ParamList      ::= Param ("," Param)*
Param          ::= Ident ":" Type
ReturnTy       ::= "-" ">" Type          -- lexed as Minus, Gt (two tokens; no `Arrow` token)
Type           ::= Path                  -- a dotted/pathsep type name

CompositeDef   ::= "composite" Ident "{" (CompositeField | CompositeItem)* "}"
CompositeField ::= Ident ":" Type
CompositeItem  ::= ProcDef | ActorDef     -- proc here is a *method* (implicit `self` param)

ActorDef       ::= "actor" "{" ActorState* "}"
ActorState     ::= ("start"? "state" Ident) (SingleTransition | CondTransition{2,})
SingleTransition ::= "=>" Ident ("do" Expr)?
CondTransition ::= "on" Expr "=>" Ident ("do" Expr)?
                    -- a state must have EITHER exactly one unconditional
                    -- transition OR two-or-more conditional ones; 1 conditional
                    -- transition is a parse error (see actor.rs test
                    -- `actor_single_conditional_invalid`), and 0 transitions
                    -- is also a parse error.

BindingDecl    ::= "let" Ident "=" ( "const" Expr | InitExpr )
InitExpr       ::= "new" Type "{" FieldInit ("," FieldInit)* "}"
FieldInit      ::= Ident ":" ( Ident            -- FieldValue::Ref
                              | InitExpr         -- FieldValue::Inline (nested `new`)
                              | Expr )           -- FieldValue::Expr (fallback)

RouteDef       ::= "route" Ident "=" String Block
AutomationDef  ::= "automation" Ident "=" String Block
StartupBlock   ::= "startup" Block

Block          ::= "{" Stmt* Expr? "}"          -- trailing bare Expr = tail value
Stmt           ::= "let" Ident "=" Expr ";"
                  | "launch" Path "(" ArgList? ")" ";"
                  | "fork"   Path "(" ArgList? ")" ";"
                  | "send" Expr Path "(" ArgList? ")" ";"   -- Expr = loco selector
                  | Block                                   -- bare nested block (no `;`)
                  | Expr ";"

Expr (Pratt, low→high precedence):
  Or (0) < And (1) < { Eq Ne Lt Gt Le Ge } (2) < { Add Sub } (3)
  < Unary (`not`, unary `-`, right-assoc, chainable) < Postfix < Atom
Postfix        ::= Atom ( "." Ident                       -- field access
                         | "." Ident "(" ArgList? ")"      -- method call
                         | "(" ArgList? ")" )*              -- function call
                    -- chained arbitrarily, left to right
Atom           ::= Literal | Path | "if" Expr Expr ("else" Expr)?
                  | "(" Expr ")" | Block
Path           ::= Ident ("::" Ident)*
```

Notable grammar facts, some of which diverge from `RAIL_SYNTAX.md`:

- **No `return` keyword and no `for` loop production**, despite `for` being a
  reserved token (see §2.1).
- **`if` is *always* an expression**, usable directly as a statement (via
  `Expr ";"`) or as a tail-position value. There is no separate "if
  statement" grammar rule.
- **Field-init values only allow three shapes**: a bare name reference, a
  nested `new` (inline composite/device init), or an arbitrary expression —
  in that parse-order priority (`ref_value`, `init_value`, `expr_value` tried
  in that order in `binding.rs`/`field_init_parser`).
- **`InitKind` has exactly one variant, `Named`.** The AST models it as an
  enum for forward-compatibility, but positional (unlabeled) `new Type(a, b)`
  syntax does not exist in the grammar today — `RAIL_SYNTAX.md`'s note that
  "only named init syntax compiles" (under "Recently Closed" in
  `GAP_REGISTER.md`) is consistent with this.
- **Composite methods get an implicit `self` parameter** injected only at the
  *type* level (`define_composite` in `semantic/env/declare.rs` prepends
  `Param(intern("self"), composite_ty)`), not in the AST's `ProcDef.params` —
  the parsed method signature never mentions `self` syntactically; it is
  purely a type-checker/HIR convention (see §4.5).
- **Actors are always anonymous** (`ActorDef` has no name field) and can only
  appear inside a `composite` body; a top-level `actor Foo { ... }` is a
  parse error (verified: `program.rs` test `top_level_actor_invalid`).
  However `ActorDef`'s states/transitions are parsed into the AST but **the
  type checker and HIR builder never visit `CompositeItem::Actor` at all** —
  `check_module`/`walk_comp`/`HirBuilder::build` all pattern-match
  `CompositeItem::Proc` explicitly and silently skip `CompositeItem::Actor`.
  **Actors parse but are never type-checked, resolved, or lowered** — this
  looks like a real gap/bug: an actor body containing an unresolvable name or
  type error would currently compile silently since nothing ever visits it.
- **`launch`/`fork`/`send` require their call argument to literally be a
  `Call` or `MethodCall` expression** — enforced by construction (the parser
  always wraps the parsed callee+args into an `ExprKind::Call`), not by a
  post-hoc check, so e.g. `launch some_binding;` (no parens) is a parse
  error, not a type error.
- Parenthesized expressions (`ExprKind::Paren`) are **structurally transparent
  during HIR building** (`HirBuilder::build_expr` special-cases `Paren` and
  recurses into the inner expression, panicking if `Paren` reaches
  `build_expr_kind` directly) but are **not** collapsed during name resolution
  or type checking — `Resolve::walk_expr` and `TypeChecker::infer_expr_inner`
  both handle `Paren` by simple recursion, assigning the paren node itself a
  type/NodeId entry distinct from its inner expression's.

---

## 3. Semantics

Grounded in `semantic/env/*.rs` (module discovery, imports, builtins) and
`semantic/check/{resolve,rib,namespace}.rs` (name binding).

### 3.1 Module model

A **module** is either a `File` (one `.rail` file, holding a parsed `Program`
plus a per-file `Namespace`) or a `Folder` (a directory, holding a
name→child-module map). `Env::build` (`semantic/env/mod.rs`) walks the source
directory recursively (`walk_dir`), building this tree in one pass, then runs
five more passes in strict sequence:

1. **`register_builtins`** — injects device types (`turnout`, `signal`,
   `sensor`, `loco`, `roster`) plus an implicit unnamed `loco` device type
   into every file's namespace (§5).
2. **`declare`** — registers every top-level name (composite, proc, route,
   automation, startup) into its owning file's namespace, without resolving
   field/param *types* yet. Duplicate top-level names are diagnosed here.
3. **`resolve_imports`** — resolves each `import` declaration's path to a
   target `ModuleId` by walking the folder tree by name segments, then writes
   the import into the importing file's namespace. Selected imports
   (`import x::{A, B}`) are checked for privacy (importing a `Visibility::Private`
   proc is an error) — **but this privacy check only applies to procs**, not
   composite/type names (there is no equivalent check in
   `lookup_type_path`/`Namespace::insert_type`, and `CompositeDef`/`Type` have
   no visibility field at all in the AST — composites appear to always be
   importable regardless of any notion of privacy).
4. **`define`** — resolves every type annotation (param types, field types,
   return types) to a concrete `Ty`, populating `DefStore` with full
   `ProcDef`/`CompDef` records. Unknown type names degrade to `Ty::Error`
   (with a diagnostic) rather than aborting the pass.
5. **`Resolve::resolve`** — a scope-based (rib-stack) walk resolving every
   identifier *use* to either a local binding (`BindId`) or a proc reference
   (`Id<ProcDef>`), writing results into per-file `binds`/`proc_refs` maps
   keyed by `NodeId`.

If any diagnostics were emitted, `Env::build` returns `Err` and no later
pipeline stage runs (see `compile.rs`).

### 3.2 Namespaces are two-tier, not one

Each file's `Namespace` (`semantic/check/namespace.rs`) has **separate maps**
for types (`Spur → Ty`) and procs (`Spur → (Id<ProcDef>, Visibility)`) — a
name can exist simultaneously as a type and a proc name without collision
(this is why device *method names* like `throw`/`is_active` are never
inserted into the proc namespace at all — see §5 — they live only inside
`DeviceDef.methods` and are looked up via method-call resolution, never via
plain-path resolution).

There is **no separate "state" namespace** despite `ast.rs`'s doc comment on
`ActorState` claiming "the state name is an `Ident` — it goes into the *state*
namespace (separate from both types and values) during name resolution."
**This is false as implemented**: since actors are never visited by
`Resolve`/`TypeChecker`/`HirBuilder` (§2.3), no state namespace exists
anywhere in the code — the doc comment describes an aspiration that was never
built. Flag as doc/code mismatch.

### 3.3 Scoping (ribs)

`RibStack<BindId>` (`semantic/check/rib.rs`) is a plain stack of
name→`(BindId, Option<Ident>)` maps. A new rib is pushed per proc body, per
route/automation/startup body (with a synthetic `loco` binding injected via
`inject_loco`, giving every route/automation/startup body an implicit `loco`
variable of type `Ty::Unit` — its type is never anything more specific; no
device type currently backs it), and per nested block. Plain `proc` bodies
also get this synthetic `loco` injected (`walk_proc` calls `inject_loco`) —
so `loco` is available inside *every* proc, not only routes/automations,
which may or may not be intentional (worth confirming against
`CONTROLLER_INTEGRATION.md`'s throttle model).

Name lookup order for a bare identifier (`Resolve::resolve_path`):
1. Rib stack (local bindings, closest scope first) — checked first, always.
2. Namespace proc lookup (`Namespace::resolve_proc`), which itself checks
   local procs then each import (wildcard imports checked for any match;
   selected imports checked against the selection list).
3. Otherwise: "cannot find `X` in this scope" diagnostic.

Because ribs are checked strictly before the namespace, **a local `let`
binding shadows a same-named proc**, including an imported one, silently — no
shadowing warning is produced anywhere in the pipeline.

`let`-vs-`let` shadowing (re-declaring the same name, either in the same
scope or in a nested scope) is **permitted by design** — `RibStack::insert`
is a plain `HashMap::insert`, so the newer binding simply wins, matching
Rust's own shadowing behavior. There is no shadowing-prevention diagnostic
to add here; a previous dead guard against it lived in
`semantic/env/builtins.rs` (removed — it could never fire, since builtin
registration runs before any user declaration exists to shadow).

### 3.4 Import semantics gap

`Namespace::lookup_type_path` (namespace.rs) resolves types through *any*
import unconditionally, treating `ImportKind::Selected` exactly like
`ImportKind::Wildcard` (the `Selected(_names)` arm ignores the name list and
falls through to the same lookup as wildcard). **This means `import
foo::{SomeProc}` — nominally selecting only `SomeProc` — still exposes every
*type* name from `foo`, even ones not listed.** Only proc resolution
(`resolve_proc`) actually respects the selection list. This is either a real
bug or an intentional-but-undocumented asymmetry (types vs. procs) — worth a
closer look during the review pass.

### 3.5 Evaluation order

There is no runtime/interpreter in this codebase — "evaluation order" here
means compile-time HIR construction order and, indirectly, generated-code
side-effect order. HIR building (`builder.rs`) walks statements strictly in
source order and each expression's sub-expressions are built before the
parent (post-order for the pool, but children are always built before their
parent's `Id<HirExpr>` is allocated — see `build_expr`, which allocates the
parent's ID *after* recursing isn't quite right either: actually `build_expr`
allocates the **current** node's id *before* calling `build_expr_kind`, which
recurses into children — so parent IDs are numerically lower than child IDs
within a block's pool, the reverse of what post-order numbering would imply).
Argument evaluation order for calls/method calls follows AST left-to-right
order consistently through resolution, type-checking, and HIR building — no
reordering pass exists.

---

## 4. Type System

Grounded in `semantic/ir/ty.rs`, `semantic/check/typechecker.rs`, and
`semantic/check/ctx.rs`.

### 4.1 The `Ty` enum

```rust
enum Ty {
    Int, Float, Bool, String, Char, Pin, Condition,
    Composite(Id<CompDef>), Proc(Id<ProcDef>), Device(Id<DeviceDef>),
    Error,
    Unit,          // #[default]
}
```

- **`Pin`** is a distinct scalar type representing an allocated VPIN (see
  §6.4) — used as the constructor-arg type for auto-allocated device fields.
  There is no user-facing literal of type `Pin`; it only ever appears as a
  compiler-synthesized value (`Value::UnallocatedPin` pre-allocation,
  `Value::Int` post-allocation, oddly enough — see the note below).
- **`Condition`** is the type of device *predicate* methods (`is_red`,
  `is_active`, `is_thrown`, etc. — anything whose name matches the hardcoded
  list in `builtins.rs`'s `is_condition` check). It is accepted anywhere
  `Bool` is expected in an `if` condition (`infer_if` explicitly allows
  `cond_ty != Ty::Bool && cond_ty != Ty::Condition` as the *only* two
  acceptable condition types) but **`Condition` has no binary/unary operators
  defined on it at all** — `infer_binary`/`infer_unary` never mention
  `Ty::Condition`, so `s.is_red() and s.is_green()` cannot type-check (the
  `And`/`Or` arms require both sides to literally be `Ty::Bool`). This means
  `Condition` values can only be used bare in `if`, never combined — a real
  usability gap, and also inconsistent with EXRAIL condition combinators
  which do allow logical composition on the C++ side (per
  `RECODE_NAME_RESOLUTION_GAPS.md`/`GAP_REGISTER.md` P2 items on
  IF/IFNOT/IFGTE).
- **`Error`** is the standard error-suppression sentinel: once a
  sub-expression fails to type, its type becomes `Error`, and every
  containing operator/call quietly avoids cascading a second diagnostic for
  the same root cause (checked pervasively via `is_error()` guards).
- **`Ty` derives `PartialEq` but not `Eq`/`Hash`**, and comparisons like
  `Ty::Composite(a) == Ty::Composite(b)` compare the underlying `Id<CompDef>`
  by index — meaning two structurally-identical-but-distinct composite
  *definitions* are never equal, which is correct/expected nominal typing
  behavior, not structural.

### 4.2 Inference approach: synthesis only, not bidirectional

The task brief for this document specifically asked me to verify whether the
type checker is "bidirectional" (as some doc might claim) rather than assume
it — **no doc in this repo (including `CLAUDE.md` and `GAP_REGISTER.md`)
actually claims bidirectional checking**, so this was a hypothesis to falsify
rather than a correction to make. Having read `typechecker.rs` in full: it is
a **pure bottom-up synthesis (inference) checker**. Every recursive entry
point is named `infer_*` (`infer_expr`, `infer_binary`, `infer_call`, ...) and
always *computes* a type from its subexpressions; there is no `check_expr(expr,
expected_ty)` counterpart anywhere, and no expected-type parameter is ever
threaded downward except as a post-hoc equality comparison (e.g.
`infer_call`'s per-argument loop compares each *synthesized* argument type
against the callee's declared parameter type — that's synthesize-then-compare,
not push a `expected_ty` down into a check-mode sub-call). Return-type
annotations are handled the same way (`check_proc` synthesizes the whole body
via `infer_block`, then compares against the declared `ret_ty` afterward). So:
**this is a synthesis-only (Hindley–Milner-adjacent but non-generalizing,
non-unifying) checker, not bidirectional** — worth keeping this framing
precise in any future doc, since "bidirectional" is a specific technical claim
this implementation doesn't back up.

### 4.3 Binary/unary operator typing rules (as implemented)

- `Add`/`Sub`: both operands equal type and `is_numeric()` (`Int` or `Float`) → result is that type. Mismatched or non-numeric operand types are flagged individually (each side gets its own error if it's the culprit).
- `Eq`/`Ne`: both operands equal type (any type, not just numeric) → `Bool`. No restriction on comparing e.g. two `Ty::Device` values structurally by `Id` — this would presumably always be false/true trivially rather than a type error, since `Ty::Device(a) == Ty::Device(b)` is legal Rust but semantically comparing device *type identity*, not device *instance* identity; there is no operator overload distinguishing these, and no runtime equality exists to check instance identity against (all such comparisons are compile-time-only via constant folding, see §6.5, and non-constant comparisons of `Composite`/`Device`-typed exprs would type-check but have no lowering — untested territory).
- `Lt`/`Gt`/`Le`/`Ge`: both operands `is_numeric()` → `Bool`.
- `And`/`Or`: both operands strictly `Ty::Bool` → `Bool` (as noted in §4.1, `Condition` is excluded here).
- `Not`: operand `Ty::Bool` → `Bool`.
- `Neg` (unary `-`): operand `is_numeric()` → same type.

### 4.4 `if`/`else` typing

- Condition must be `Bool` or `Condition` (§4.1).
- No `else`: result type is always `Unit`, regardless of the `then` branch's
  type — i.e. `if true { 42 }` type-checks (as `Unit`) even though the `then`
  branch produces an `Int` that is then discarded. No "value discarded"
  warning is emitted.
- With `else`: both branches must produce the same type; on mismatch, an
  `IfBranchMismatch` error is raised but the checker still returns the
  `then` branch's type (error-recovery convention, not a real unification).

### 4.5 Device & composite typing

- **`DeviceDef`** (builtin, see §5) and **`CompDef`** (user `composite`) share
  the same shape conceptually: a field list (`SmolVec<Field>`, `Field(Spur,
  Ty)`) plus a method list (`SmolVec<(Spur, Id<ProcDef>)>`). Composite methods
  are ordinary `ProcDef`s with an injected leading `self: <composite type>`
  parameter (see §2.3); device methods are also `ProcDef`s with an injected
  `self: Device(id)` parameter, but device methods are *also* mapped through
  `DeviceMethod::from_name` (`ir/ty.rs`) to one of a fixed enum of EXRAIL
  intrinsics — so a device method call resolves to **two** things
  simultaneously: a `ProcDef` (used for arity/type checking, mirroring
  composite methods) and, if the receiver type is `Ty::Device`, a
  `DeviceMethod` intrinsic tag (used by the HIR builder to emit an
  `IntrinsicCall` instead of a generic `HirExprKind::Call`). This dual
  encoding is why `resolve_method`/`infer_method_call` special-case `Ty::Device`
  vs `Ty::Composite` explicitly in `typechecker.rs`.
- **Constructor typing (`new Type { ... }`)** goes through
  `infer_init_expr`, which: resolves the type, fetches its field list via
  `ctx.init_fields` (works for `Composite` and `Device` only — anything else,
  e.g. `new Int {}`, is a `TypeNotConstructable` error), computes an
  "auto-allocated mask" (`ctx.auto_allocated_mask`, driven by
  `DeviceDef.pin_requirements`) to know which fields the user is *not*
  expected to supply (VPIN-backed fields), then checks named-field coverage:
  every non-auto field must be supplied exactly once, with matching type,
  and duplicate field names are flagged. Constructor argument count/type
  checks are purely nominal — a composite/device with fields
  `[Int, Bool]` requires named args `a: <int-expr>, b: <bool-expr>` (or
  whatever the actual field names are), not positional matching.
- **Field access (`recv.field`)** requires `recv`'s type to be
  `Ty::Composite` specifically — `Ty::Device`-typed values have no field
  access whatsoever (`infer_field_access` only handles `Ty::Composite`;
  anything else, including `Ty::Device`, is a `FieldAccessOnNonComposite`
  error). This is consistent with devices exposing only *methods*, never
  fields, from user code — even though `DeviceDef` internally does have a
  `fields` list (used only by the constructor and by HW allocation, never by
  field-access syntax).

---

## 5. Standard Library / Built-in Device Types

Grounded in `semantic/env/builtins.rs` and `stdlib.rs`.

### 5.1 A significant doc/code mismatch: `stdlib.rs` is dead code

`stdlib.rs` doc comment states plainly: *"Each file in `stdlib/` is embedded
at compile time via `include_str!` and registered as a virtual module during
compilation."* `CLAUDE.md` repeats this claim near-verbatim: *"`stdlib.rs`
embeds default Rail source (prelude + built-in device types) that gets
injected during `Env::build`."*

**Neither claim is true of the current implementation.** A repo-wide grep for
`PRELUDE_SOURCE`, `TURNOUT_SOURCE`, `SENSOR_SOURCE`, `SIGNAL_SOURCE`,
`LOCO_SOURCE`, or `stdlib::` outside of `stdlib.rs` itself returns **zero
hits**. The five `include_str!` constants (`prelude.rail`, `turnout.rail`,
`sensor.rail`, `signal.rail`, `loco.rail`) are defined and exported but never
read, parsed, or injected as a virtual module anywhere in `Env::build` or
elsewhere in the pipeline. The actual built-in device types come entirely
from a hardcoded Rust table, `DEVICE_TYPES`, in
`semantic/env/builtins.rs::register_builtins` — a plain `&[(&str, DeviceKind,
&[Field], &[Method], &[PinKind])]` const array, not parsed Rail source at
all. **This is the most significant finding of this pass**: either the
`stdlib/*.rail` files and their wiring were removed/never finished and the
doc comments are stale, or there is a whole intended code path
(parse-the-prelude-as-a-module) that silently never runs. Given that
`stdlib/*.rail` files apparently still exist on disk (per `include_str!`
succeeding at build time), this reads as an abandoned migration rather than
an oversight — worth resolving explicitly (either wire it in, or delete the
dead module and correct `CLAUDE.md`).

### 5.2 Built-in device types (`DEVICE_TYPES`, actually wired)

| Type name | `DeviceKind` | Fields | Methods | Pin requirement |
|---|---|---|---|---|
| `turnout` | `Turnout` | `pin: Pin` | `throw, close, is_closed, is_thrown` | `DigitalOut` |
| `signal` | `Signal` | `pin: Pin` | `red, green, amber, is_red, is_green, is_amber` | `DigitalOut` |
| `sensor` | `Sensor` | `pin: Pin` | `wait, is_active` | `DigitalIn` |
| `loco` | `Loco` | `addr: Int` | `forward(speed), reverse(speed), stop, set_speed(speed), function_on(n), function_off(n)` | none (no VPIN) |
| `roster` | `Roster` | — | — | — |

Every "is_*" method (`is_red`, `is_green`, `is_amber`, `is_closed`,
`is_thrown`, `is_active`) is special-cased by name in `register_builtins`
(the `is_condition` local closure/match) to get return type `Ty::Condition`
instead of `Ty::Unit`. All other methods return `Ty::Unit`.

An **implicit unnamed loco device type** (`DeviceKind::ImplicitLoco`) is also
registered globally (not per-module-namespace, unlike the table above — it
has no type *name* at all, it's only reachable via the synthetic `loco`
*binding* injected into every proc/route/automation/startup body, see §3.3).
It shares the same six methods as `loco` (`forward`, `reverse`, `stop`,
`set_speed`, `function_on`, `function_off`) but is a structurally distinct
`DeviceDef`/`Ty::Device(id)` from the named `loco` type — so
`Ty::Device(loco_type_id) != Ty::Device(implicit_loco_id)` even though they
expose identical method sets. `DeviceKind` has additional variants
(`PinTurnout`, `DccTurnout`, `ServoTurnout`, `VirtualTurnout`, `DccSignal`,
`ServoSignal`) that are **never produced by `register_builtins`** — they only
appear in `optimizer/passes/allocate.rs`'s exhaustive match arms (device-name
lookup tables) and in test helpers, suggesting a planned expansion of the
turnout/signal hierarchy that hasn't been surfaced through `builtins.rs` yet.

### 5.3 The `#[intrinsic(Name)]` attribute is also unused

`ProcDef.intrinsic: Option<Spur>` is parsed from an optional
`#[intrinsic(Ident)]` attribute preceding any `proc` definition
(`parser/combinator/proc.rs`). A repo-wide grep for `.intrinsic` accesses
outside the parser turns up nothing — the field is populated by the parser
and then **never read** by declare/define, the type checker, or the HIR
builder. Combined with §5.1, this strongly suggests the intended design was:
user-visible EXRAIL intrinsics (`AT`, `AFTER`, `FOLLOW`, etc. — see
`GAP_REGISTER.md` §1–3) would be declared as `#[intrinsic(X)] proc name(...)`
stubs inside the (currently-unwired) `prelude.rail`, and calls to them would
lower directly to the named EXRAIL macro. None of that plumbing is connected
today; actual device-method-to-EXRAIL lowering instead goes through the
separate, hardcoded `DeviceMethod`/`IntrinsicCall` enums (§4.5, §6.5).

---

## 6. Compiler Architecture

Grounded in `compile.rs`, `core/*.rs`, `optimizer/*.rs`, `codegen/hw/*.rs`.
The EXRAIL-target side of codegen (`codegen/lower/*`, `codegen/render/*`,
`codegen/ir.rs`) is intentionally kept brief here per the task brief — it's
covered by a sibling document.

### 6.1 Pipeline stages (`Session::compile`, `compile.rs`)

```
Env::build            parse all .rail files, register builtins, declare,
                       resolve imports, define, resolve names
  ↓ Env<'prog>  (holds IdVec<ModuleKind>, DefStore, arena)
TypeChecker::check     per-module synthesis type-checking (§4)
  ↓ TcSnapshot { nodes: NodeId→Ty, resolved: NodeId→ResolvedKind }
  -- errors here HARD STOP the pipeline (Err(PipelineError::CompileErrors))
HirBuilder::build      walks TcSnapshot + module tree, builds HirProgram
  ↓ HirProgram { store, proc_bodies, startup_proc, init_bodies }
optimizer::passes::allocate::apply   walks init_bodies, assigns VPINs
  ↓ mutates HirProgram in place, returns AllocateResult (boards/pins/errors)
  -- NOTE: allocation errors are NOT currently treated as a hard pipeline
  -- stop in compile.rs — `allocate_result.errors` is folded into
  -- `AllocationResult` and returned as part of a successful `CompileOutput`;
  -- only lowering (`lower_to_exrail`) and type-checking errors abort the
  -- pipeline via `?`. A caller that ignores `CompileOutput.allocation.errors`
  -- would silently ship a program with an unallocated/failed pin. This
  -- looks inconsistent with the "D-02: hard error on allocation failure"
  -- comment inside `allocate.rs` itself, which asserts allocation failure
  -- *should* be treated as fatal by "the caller" — but `Session::compile`,
  -- the one caller in this codebase, does not enforce that.
Optimizer::optimize    fixed-point loop (≤20 iterations): const_fold →
                       specialize → inline → dce, repeat until no change
  ↓ HirProgram (optimized)
hir.lower_to_exrail    HIR → ExrailProgram (codegen/lower/*, out of scope here)
  -- errors here HARD STOP (Err(PipelineError::LowerErrors))
render                 ExrailProgram → C++ header text (out of scope here)
```

Each stage's error type is distinct and non-interchangeable
(`Diagnostic`/`CompileError`/`LowerError`, unified only at the very top via
`PipelineError`, `error.rs`) — later stages assume all earlier-stage
invariants hold (e.g. `TcSnapshot` is `.expect()`'d present once
type-checking reports zero errors, per `CLAUDE.md`, confirmed in
`compile.rs`).

### 6.2 Arena & typed-ID architecture

Two independent memory strategies coexist deliberately:

- **The AST is arena-allocated** (`bumpalo::Bump`, lifetime `'prog` threaded
  through `Session::compile` and `Env<'prog>`). Nodes like `Expr`,
  `ProcDef`, `Block` are `&'prog T` references or small `Copy` handles
  (`Expr` itself is a 3-word struct: `kind: &'bump ExprKind`, `span`, `id`).
  This means the AST is immutable after parsing and cheap to share/copy by
  reference; nothing is ever freed individually, the whole arena drops at
  once at the end of compilation.
- **The HIR and definition store use typed numeric IDs**
  (`core::id::Id<T>`, `core::id_vec::IdVec<T>`, `core::id_map::IdMap<K,V>`).
  `Id<T>` is a `PhantomData`-tagged `usize` — distinct `T`s produce
  non-interchangeable ID types at compile time (an `Id<ProcDef>` cannot be
  used where an `Id<BindDef>` is expected, even though both are just
  `usize` underneath). `IdVec<T>` supports **two-phase construction**:
  `allocate()` reserves a slot (returns an `Id<T>` immediately, useful for
  forward references before a value is computable), `assign(id, value)` fills
  it later. In debug builds, `IdVec::get`/`assign` assert the slot has been
  filled exactly once (`assigned` flag on `Slot<T>`) — this is a real
  use-before-assign safety net during development, but it is **compiled out
  in release builds** (`#[cfg(debug_assertions)]`), meaning a code path that
  reads an unassigned slot in a release build silently returns whatever
  `Option::unwrap()` would do on `None` — actually, checking `IdVec::get`
  more carefully: `self.slots[id.index()].as_ref().unwrap()` — in release
  mode without the debug assert, an unfilled slot's `value` is still `None`,
  so `.unwrap()` still panics, just with a generic Rust panic message instead
  of the descriptive one. So the debug/release difference is diagnostic
  quality only, not a soundness gap — worth confirming this reasoning holds
  during the actual review, since it's a subtle point.
- **`IdMap<K, V>`** (used for `HirProgram.proc_bodies`/`init_bodies`) is a
  simpler `Vec<Option<V>>` with no assigned-tracking at all — `insert`
  resizes-and-overwrites; there is no protection against double-insertion or
  reading a never-inserted key beyond the `Option` itself.
- **Every block owns its own flat `IdVec<HirExpr>` pool** (`HirBlock.exprs`),
  not a single program-wide expression arena. This is a deliberate design
  choice per the doc comments — it keeps inlining/specialization to a
  "pool merge + ID rebase" operation and makes blocks independently
  processable by later passes. The tradeoff: `Id<HirExpr>` is **only valid
  relative to the specific block/pool it was allocated from** — nothing in
  the type system prevents accidentally indexing one block's pool with an
  `Id<HirExpr>` minted in a different (e.g. parent or sibling) block. The
  `GAP_REGISTER.md` "Recently Closed" entry *"`for_children` Block — Done —
  fixed cross-pool ID aliasing (specialize overflow)"* documents a real past
  bug of exactly this shape; the current `for_children`/`for_children_mut`
  helpers in `ir/program.rs` handle nested `HirExprKind::Block` by descending
  into the block's *own* `exprs` pool explicitly (see the local `foreach`
  closure in `for_children`), which is the fix — but this is a structural
  hazard that could recur wherever new code manually indexes across a block
  boundary without going through these helpers. Worth specifically probing
  for during the review.

### 6.3 HIR shape (`semantic/ir/program.rs`)

- `HirProgram { store: DefStore, proc_bodies: IdMap<ProcDef, HirProc>,
  startup_proc: Option<Id<ProcDef>>, init_bodies: IdMap<BindDef, InitBody> }`
- `HirProc { kind: ProcKind, params: SmolVec<Id<BindDef>>, body: HirBlock }`
- `HirBlock { exprs: IdVec<HirExpr>, stmts: Vec<HirStmt>, terminator:
  HirTerminator }` — `HirTerminator` is `Expr(Id<HirExpr>) | Unit`, mirroring
  the AST `Block`'s `tail: Option<Expr>` but with `Unit` made explicit rather
  than `None`.
- `HirExpr { kind: HirExprKind, ty: Ty, span }` — every HIR expression node
  carries its already-resolved type inline (no separate type map needed
  post-HIR, unlike the AST/`TcSnapshot` split).
- `HirExprKind` variants: `Const(Value)`, `BindRef{name, id}`,
  `Call{callee: Id<ProcDef>, args}`, `IntrinsicCall(IntrinsicCall)`,
  `FieldAccess{receiver, comp, field: usize}` (fields addressed **by
  positional index**, not name, post-HIR), `MakeComposite{ty, args}`,
  `Binary`, `Unary`, `If`, `Block(HirBlock)` (nested blocks in expression
  position keep their own sub-pool, recursively).
- Top-level `let x = new Type {...}` bindings get a **separate** typed tree,
  `InitBody { exprs: IdVec<HirExpr>, root: Id<HirExpr> }`, stored in
  `HirProgram.init_bodies` rather than inside any proc body — these are the
  trees that HW allocation (§6.4) and constant folding both walk explicitly
  and separately from `proc_bodies`.

### 6.4 HW allocation (`optimizer/passes/allocate.rs`, `codegen/hw/*`)

Two-phase, and must run before every other optimizer pass (enforced by
pipeline ordering in `compile.rs`, not by any internal guard — nothing
prevents a future refactor from accidentally reordering this call relative
to `Optimizer::optimize`, since they're just two sequential function calls in
`compile.rs` with no type-level dependency enforced between them):

1. **Board allocation** (`codegen::hw::allocator::allocate`): given a
   `HardwareConfig` (parsed from TOML — board *types* with an address range
   and pin capabilities, plus board *instances* with an optional explicit
   I2C address or an auto-assign count), produces a flat `Vec<AllocatedBoard>`
   with sequential VPIN-offset ranges. Explicit addresses are claimed first
   (phase 1), then count-based instances auto-fill remaining free addresses
   in ascending order (phase 2) — so board ordering in the final VPIN space
   depends on *iteration order of `config.instance`* combined with which
   entries have an explicit `address`, not simply declaration order; this is
   a source of allocation-order fragility if a user reorders their config.
2. **Pin allocation** (`walk_init_body` in `allocate.rs`): recursively walks
   every `InitBody` (bottom-up via `for_children_mut`), and for each
   `MakeComposite` whose type is `Ty::Device`, consults `DeviceDef
   .pin_requirements` (a `Vec<Option<PinKind>>` parallel to the field list)
   to find which constructor args need a VPIN, replacing the placeholder
   `Value::UnallocatedPin` argument expression with a new
   `HirExprKind::Const(Value::Int(vpin))` node of type `Ty::Pin`. Allocation
   walks boards in table order and claims the first board with a matching
   `PinKind` and remaining capacity (`find_free_pin`); if none match, this is
   a genuine hard error (`LowerErrorKind::AllocationFailed`) — though see the
   §6.1 note that `Session::compile` does not currently propagate this as a
   pipeline-stopping error.
3. VPIN itself is represented as a **plain `Ty::Int`/`Value::Int`** once
   allocated (not a dedicated `Value::Pin` variant) — `Ty::Pin` only exists
   pre-allocation as the type of `Value::UnallocatedPin`. This means nothing
   in the type system distinguishes "a VPIN integer" from "a user integer
   literal" once allocation has run, which is consistent with how EXRAIL
   itself treats VPINs (bare integers) but does remove a potential source of
   post-allocation type safety.

### 6.5 Optimizer passes (`optimizer/driver.rs`, `optimizer/passes/*.rs`)

Two independent driver entry points exist with the **same four-pass loop
body** but different iteration caps — `optimizer::driver::Optimizer::optimize`
(bounded at 20 iterations, used by `compile.rs`) and
`optimizer::passes::run_all` (unbounded `loop`, not called from `compile.rs`
at all as far as this reading found — likely a test/tooling entry point,
possibly dead code worth confirming). Both run, per iteration:

1. **`const_fold`** — bottom-up constant folding over both `init_bodies` and
   `proc_bodies`. Folds `MakeComposite` (once all args are `Const`) into a
   single `Value::Composite`/`Value::Device`, folds `FieldAccess` on a
   folded composite/device into the underlying field value, folds
   arithmetic/comparison/logical binary and unary ops on `Const` operands,
   and folds `if` with a `Const(Bool)` condition into whichever branch is
   taken (including collapsing to `Unit` if the untaken `else` doesn't
   exist). **Deliberately does not fold `BindRef`s whose bound value is a
   `Value::Device`** — the code comment explains this is intentional: device
   *instance identity* must survive folding so hardware-ID mapping stays
   correct downstream, even though every other value kind gets folded away
   once its binding is known.
2. **`specialize`** — a monomorphization pass: for every `Call` whose
   arguments are *all* constant-foldable, synthesizes a specialized
   proc (fresh `Id<ProcDef>`, name suffixed with a hash of the argument
   values) with those argument values substituted directly into the body
   (`specialize_proc`/`block_subst_binds`), caches it in `MonoCtx` keyed by
   `(Id<ProcDef>, Arc<[Value]>)` so repeated identical calls reuse the same
   specialization, then rewrites the call site to target the specialized
   proc with **zero arguments** (`args: Arc::new([])`). This is a real
   compile-time-only specialization, not lazy/JIT — every possible constant
   call shape gets its own fully-substituted proc body baked into the final
   HIR.
3. **`inline`** — `optimizer/passes/inline.rs` is **a two-line stub**:
   `pub fn apply(_program: &mut HirProgram) -> bool { false }`. It is wired
   into both driver loops (`Optimizer::optimize` and `passes::run_all`) as
   if it were a real pass, but it does nothing and always reports
   "no change." Despite the module doc comment ("replaces call sites with
   callee bodies when profitable"), **there is no inlining implementation at
   all** currently. This is worth flagging clearly: any doc or mental model
   that assumes proc calls get inlined is currently wrong; the only call-size
   reduction actually happening is via `specialize` (which only fires for
   fully-constant-argument calls) and separately via DCE removing unused
   call results (not unused call *bodies*).
4. **`dce`** — a liveness-based dead-code eliminator operating on
   `Id<BindDef>` liveness: walks each proc body computing which bindings are
   ever read (`live: HashSet<Id<BindDef>>`), then removes statements whose
   only effect was producing an unread binding. Notably conservative in a few
   places: `IntrinsicCall` and generic `Call` are **never** considered dead
   regardless of `used` (both return `false`/"not dead" unconditionally in
   `dce_expr`), i.e. calls are always assumed to have side effects and are
   never eliminated even if their result is discarded — reasonable for
   intrinsics (hardware side effects) and plausibly conservative-by-design
   for plain calls (Rail procs are not known to be pure), but this does mean
   a truly pure, unused-result user proc call is never DCE'd.

The loop terminates when a full pass-cycle reports no `changed` flag from any
pass, or after the iteration cap — there is no cycle/non-termination
detection beyond the cap itself; a pathological pass interaction (e.g. two
passes that keep undoing each other's changes) would simply run to the cap
and stop, silently, without any warning that the fixed point wasn't reached.

---

## 7. Known Gaps & Limitations

`GAP_REGISTER.md` is the live source of truth for tracked EXRAIL-coverage
gaps (P0–P3 prioritized); this section is a pointer plus a few
compiler-internal gaps this reading surfaced that aren't yet in that
register:

**From `GAP_REGISTER.md`** (see that file for full detail, ETAs, and
dependencies — not duplicated here): missing `AT`/`AFTER` blocking-sensor
intrinsics (P0), `launch`/`fork`/`send` currently lower to synchronous `CALL`
instead of `START`/`START_SHARED`/`SENDLOCO` (P0, code exists but wiring is
incomplete per that doc — cross-check against §6.5's note that `inline` is
also a stub, a separate but adjacent kind of "wired but not implemented"
issue), no `RESERVE`/`FREE` block reservation (P1), no `FOLLOW` sequence
looping — and no Rail-level loop construct to drive it, consistent with `for`
being a reserved-but-unimplemented keyword (§2.1) — no `ROUTE`/`AUTOMATION`
WiThrottle-name lowering despite the IR supporting it (P1), no raw-VPIN
`IF`/`IFNOT`/`LATCH`/`UNLATCH`/`IFGTE`/`IFLT` conditions (P2), no
`POWERON`/`POWEROFF` (P2), no loco function-label metadata for `ROSTER` (P3).

**Additional gaps/inconsistencies found while reading source for this
document** (not yet in `GAP_REGISTER.md` as of this writing — candidates to
add or to investigate further in the upcoming review):

1. `stdlib/*.rail` + `stdlib.rs` prelude injection is entirely dead code;
   `CLAUDE.md` and `stdlib.rs`'s own doc comment both describe behavior that
   doesn't exist (§5.1).
2. `#[intrinsic(Name)]` proc attribute is parsed but never consumed anywhere
   (§5.3).
3. Actors (`actor { state ... }` inside a `composite`) parse successfully but
   are **never type-checked, resolved, or lowered** — `CompositeItem::Actor`
   is silently skipped by every downstream pass (§2.3). A composite actor
   with type errors or unresolvable names currently compiles without
   complaint and produces no EXRAIL output for that actor at all.
   `ast.rs`'s doc comment claiming a dedicated "state namespace" is
   correspondingly aspirational, not implemented (§3.2).
4. `ImportKind::Selected` is respected for proc imports but **not** for type
   imports — `lookup_type_path` treats selected and wildcard imports
   identically (§3.4).
5. `inline` optimizer pass is a no-op stub despite being wired into the
   fixed-point loop and documented as doing inlining (§6.5).
6. HW allocation failures are not currently propagated as a hard pipeline
   error by `Session::compile`, despite an internal comment in
   `allocate.rs` asserting they should be treated as fatal ("D-02") (§6.1,
   §6.4).
7. `for`, `impl`, and `layout` are lexed keywords with no corresponding
   grammar production anywhere — reserved but functionally dead, and
   `layout` in particular contradicts `RAIL_SYNTAX.md`'s implication (via
   its keyword table) that a `layout { }` wrapper might be meaningful syntax
   (§2.1).
8. Integer literals wider than `i64::MAX` silently wrap during lexing/parsing
   rather than erroring (§2.2).
9. String and char literals have no escape-sequence support at all — a
   literal string cannot contain an embedded `"` or a backslash (§2.1).

This document was produced by direct source reading (not by trusting
existing docs or doc comments) specifically to surface items like the above
ahead of a deeper bug-hunting review; items 1–9 are flagged with file/line
context inline in their respective sections and should be treated as
starting points for that review, not final verdicts.

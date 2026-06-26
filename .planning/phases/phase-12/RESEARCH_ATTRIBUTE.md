# Research: Attribute System for Rail Intrinsics

**Phase:** 12
**Date:** 2026-06-25
**Sources:** rustc `#[rustc_intrinsic]` pattern, Rail codebase AST/parser, EXRAIL command reference
**Status:** Complete

## 1. Rustc's `#[rustc_intrinsic]` Pattern

### Architecture

rustc separates attribute handling into three layers:

1. **Data structures** (`rustc_hir::attrs`) — defines `AttributeKind` enum and how parsed attributes look
2. **Attribute parsing** (`rustc_attr_parsing`) — converts raw `#[...]` token sequences into `AttributeKind` values via trait-based parsers
3. **Validation** (`rustc_passes::check_attr`) — validates attribute placement and semantics

### Key Traits

| Trait | Purpose | Example |
|-------|---------|---------|
| `NoArgsAttributeParser` | Attribute with no arguments: `#[attr]` | `#[rustc_intrinsic]` |
| `SingleAttributeParser` | Attribute with one value: `#[attr(value)]` | `#[inline(always)]` |
| `CombineAttributeParser` | Multiple attributes combine into one | `#[stable]` + `#[unstable]` |
| `AttributeParser` | Full state machine for complex attributes | `#[cfg(...)]` |

### `#[rustc_intrinsic]` Specifically

```rust
// rustc_attr_parsing::attributes::rustc_internal
pub(crate) struct RustcIntrinsicParser;

impl NoArgsAttributeParser for RustcIntrinsicParser {
    const PATH: &[Symbol] = &[sym::rustc_intrinsic];
    const ALLOWED_TARGETS: AllowedTargets = AllowedTargets::Always; // functions only
    const CREATE: fn(Span) -> AttributeKind = |_| AttributeKind::RustcIntrinsic;
    const ON_DUPLICATE: OnDuplicate = OnDuplicate::Error;
    const SAFETY: AttributeSafety = AttributeSafety::Normal;
}
```

rustc's `#[rustc_intrinsic]` is a marker-only attribute (no arguments). It simply flags the function as a compiler-known intrinsic. The intrinsic *name* comes from the function name itself, not an argument.

For Rail, we diverge: the intrinsic name is an explicit argument (`#[intrinsic("on")]`), which gives us flexibility to map Rail proc names to EXRAIL command names independently.

### Key Takeaway for Rail

- rustc validates attributes during parsing (syntactic) and then again during HIR lowering (semantic)
- The AST stores raw attributes (`ast::Attribute`); semantic meaning is extracted later
- We can adopt a simpler approach since Rail has far fewer attributes

---

## 2. Proposed Attribute AST Node

### 2.1 `Attribute` Struct

Add to `rail-core/src/ast.rs`:

```rust
/// A single attribute attached to a declaration, e.g. `#[intrinsic("on")]`.
///
/// Attributes are parsed as part of the declaration syntax and stored on the AST
/// node. Semantic meaning (e.g. "this proc is an intrinsic") is extracted by
/// the resolver or type checker.
///
/// Currently only proc declarations support attributes, but the same struct
/// can be reused for composites, bindings, or other items in the future.
#[derive(Debug, Clone)]
pub struct Attribute<S = SimpleSpan> {
    /// The attribute name (e.g. "intrinsic"). Interned via [`interner::intern`].
    pub name: Spur,
    /// The positional arguments, parsed as [`Literal`] values.
    /// Example: `#[intrinsic("on")]` → args = [`Literal::String("on"_spur)`]
    pub args: &'bump [Literal],
    /// Source location for the entire `#[...]` sequence.
    pub span: S,
}
```

### 2.2 `ProcDef.attributes` Field

Add an `attributes` field to `ProcDef`:

```rust
#[derive(Debug, Clone)]
pub struct ProcDef<'bump, S = SimpleSpan> {
    pub public: bool,
    pub name: Ident<S>,
    pub params: &'bump [Param<'bump, S>],
    pub ret_ty: Option<Type<'bump, S>>,
    pub body: &'bump Block<'bump, S>,
    pub span: S,
    pub id: NodeId,
    /// Attributes attached to this proc declaration (e.g. `#[intrinsic("on")]`).
    /// Parsed as a leading sequence before the `proc` keyword.
    pub attributes: &'bump [Attribute<'bump, S>],
}
```

### 2.3 Convenience Accessor on `ProcDef`

```rust
impl<'bump, S> ProcDef<'bump, S> {
    /// If this proc has a `#[intrinsic("name")]` attribute, returns the name.
    /// Returns `None` if no intrinsic attribute is present.
    pub fn intrinsic_name(&self) -> Option<Spur> {
        self.attributes.iter().find_map(|attr| {
            if attr.name == interner::intern("intrinsic") && attr.args.len() == 1 {
                if let Literal::String(name) = &attr.args[0] {
                    return Some(*name);
                }
            }
            None
        })
    }
}
```

### 2.4 Alternative Considered: Direct `intrinsic_name` Field

**Option rejected:** Putting `intrinsic_name: Option<Spur>` directly on `ProcDef`.

| | Attribute struct | Direct field |
|--|--|--|
| Extensibility | Future attributes (deprecation, doc, etc.) | Each new attribute requires field + constructor change |
| Complexity | Slightly more boilerplate | Simpler for single use-case |
| Parsing uniformity | All items parse attributes the same way | Proc-specific special-casing |
| Rustc alignment | Matches `ast::Attribute` pattern | Diverges from compiler best practice |

**Decision:** Use `Vec<Attribute>` for future-proofing and consistency.

---

## 3. Lexer Changes

### 3.1 New Tokens

Add to `rail-core/src/lexer.rs`:

```rust
#[token("#")]
Hash,
#[token("[")]
LeftBracket,
#[token("]")]
RightBracket,
```

The `#` character is currently unmapped (produces `Token::Error`). Rail comments use `//`, so `#` is available for attribute syntax.

### 3.2 Why Not a Combined `#[` Token?

A combined `PoundLeftBracket` token would be simpler for the attribute parser but would prevent `#` from being used for other purposes (future directives, preprocessor, etc.). Separate tokens are more flexible.

---

## 4. Parser Implementation (chumsky)

### 4.1 Attribute Parser Combinator

Add to `rail-core/src/parser/` — either `proc.rs` or a new `attr.rs`:

```rust
/// Parses a single attribute: `#[name(arg1, arg2, ...)]`
pub(super) fn attribute_parser<'tok, 'src, 'bump, I>(
) -> BoxedParser<'tok, 'src, 'bump, I, Attribute<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    let arg = literal_parser();  // reuses existing literal parser

    let args = arg
        .separated_by(just(Token::Comma))
        .allow_trailing()
        .collect::<Vec<_>>()
        .delimited_by(just(Token::LeftParen), just(Token::RightParen));

    let attr_body = ident_parser()  // attribute name
        .then(args.or_not().map(|opt| opt.unwrap_or_default()));

    just(Token::Hash)
        .ignore_then(just(Token::LeftBracket))
        .ignore_then(attr_body)
        .then_ignore(just(Token::RightBracket))
        .map_with(|(name, args), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
            let arena = e.state().arena;
            Attribute {
                name: name.name,
                args: arena.alloc_slice_clone(&args),
                span: e.span(),
            }
        })
        .boxed()
}
```

### 4.2 Modified `proc_def_parser`

The proc parser gains a leading `zero_or_more(attribute_parser())`:

```rust
pub(super) fn proc_def_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump ProcDef<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    // Parse leading attributes
    let attrs = attribute_parser().repeated().collect::<Vec<_>>();

    let opt_pub = just(Token::Pub).or_not().map(|p| p.is_some());
    // ... rest unchanged ...

    attrs
        .then(opt_pub)
        .then_ignore(just(Token::Proc))
        .then(ident_parser())
        .then(params)
        .then(ret)
        .then(block_parser(expr_parser))
        .map_with(
            |((((((attrs), public), name), params), ret_ty), body),
             e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let params = arena.alloc_slice_clone(&params);
                let attrs = arena.alloc_slice_clone(&attrs);
                let id = e.state().next_id();
                ProcDef::new(arena, public, name, params, ret_ty, body, span, id, attrs)
            },
        )
        .boxed()
}
```

### 4.3 Parsing Examples

| Source | Attributes Parsed |
|--------|------------------|
| `proc foo() {}` | `[]` |
| `#[intrinsic("on")] proc foo() {}` | `[Attribute { name: "intrinsic", args: [String("on")], ... }]` |
| `#[intrinsic("delay")] #[doc("waits")] proc wait() {}` | `[Attribute { name: "intrinsic", args: [String("delay")] }, Attribute { name: "doc", args: [String("waits")] }]` |
| `pub proc bar() {}` | `[]` |

### 4.4 Current Parser Structure (for context)

The current `proc_def_parser` chain (from `rail-core/src/parser/proc.rs:81-96`):

```
opt_pub
  .then_ignore(just(Token::Proc))
  .then(ident_parser())   // name
  .then(params)            // (params)
  .then(ret)               // -> RetType?
  .then(block_parser(...)) // { body }
```

Modified chain with attributes prepended:

```
attrs (zero_or_more)
  .then(opt_pub)
  .then_ignore(just(Token::Proc))
  .then(ident_parser())   // name
  .then(params)            // (params)
  .then(ret)               // -> RetType?
  .then(block_parser(...)) // { body }
```

---

## 5. Flow Through Pipeline

### 5.1 Name Resolution

In `rail-core/src/semantic/resolution.rs`, `resolve_proc` gains:

```rust
fn resolve_proc(&mut self, proc: &'bump ProcDef<'bump>) {
    // Allocate a typed ProcId (existing)
    if !self.typed_defs.contains_key(&proc.id) {
        let pid = self.alloc_proc_id();
        self.typed_defs.insert(proc.id, DefKind::Proc(pid));
    }

    // Check for #[intrinsic] attribute and record it
    if let Some(intrinsic_name) = proc.intrinsic_name() {
        // Record intrinsic in a side table for HIR/codegen
        self.typed_defs.insert(proc.id, DefKind::Intrinsic(intrinsic_name));
        // Intrinsic procs still have param/type resolution
    }

    // Existing param rib + body resolution...
    let mut param_rib = Rib::new();
    for param in proc.params {
        param_rib.insert(param.name.name, ResolvedDef::Param(param.name.id));
        self.resolve_type(&param.ty);
    }
    // ... rest unchanged
}
```

### 5.2 DefKind Extension

Add to `rail-core/src/semantic/ir.rs`:

```rust
pub enum DefKind {
    Proc(ProcId),           // existing
    Composite(DefId),       // existing
    Binding(BindingId),     // existing
    Field(DefId),           // existing
    State(NodeId),          // existing
    Builtin,                // existing
    /// An intrinsic proc: maps directly to an EXRAIL command.
    /// The Spur is the intrinsic name (e.g. "on", "delay").
    Intrinsic(Spur),
}
```

### 5.3 HIR Changes

In `rail-core/src/semantic/hir.rs`, add `intrinsic` field to HIR proc representation:

```rust
pub struct HirProcDef<'tcx> {
    pub name: Spur,
    pub params: Vec<HirParam<'tcx>>,
    pub ret_ty: Ty<'tcx>,
    pub body: HirBlock<'tcx>,
    /// If this proc is an intrinsic, the EXRAIL command name.
    /// Otherwise, a user-defined procedure.
    pub intrinsic: Option<Spur>,
}
```

Or, if we don't want to store full proc definitions for intrinsics (they never have bodies that need lowering), we can keep a separate intrinsic table in `HirProgram`:

```rust
pub struct HirProgram<'tcx> {
    pub proc_table: ProcTable<'tcx>,        // existing
    pub binding_table: BindingTable<'tcx>,  // existing
    pub startup_items: Vec<HirItem<'tcx>>,  // existing
    /// Map from intrinsic name → EXRAIL command relationship.
    /// Built at compile time by the type checker from `#[intrinsic]` annotations.
    pub intrinsics: HashMap<Spur, Spur>,    // ProcName → IntrinsicName
}
```

### 5.4 Codegen Lowering

In `rail-core/src/codegen/lower.rs`:

```rust
fn lower_call(&self, call: &MirCall) -> ExrailStmt {
    match &call.callee {
        MirOperand::Proc(proc_id) => {
            // Check if the callee is an intrinsic
            if let Some(intrinsic_name) = self.intrinsics.get(proc_id) {
                self.lower_intrinsic_call(intrinsic_name, &call.args)
            } else {
                // Regular CALL to another sequence
                ExrailStmt::Call(proc_id.0)
            }
        }
        // ...
    }
}

fn lower_intrinsic_call(&self, name: Spur, args: &[MirOperand]) -> ExrailStmt {
    match interner::resolve(name) {
        "on"  => ExrailStmt::Set(args[0].to_vpin()),
        "off" => ExrailStmt::Reset(args[0].to_vpin()),
        "delay" => ExrailStmt::Delay(args[0].to_ms()),
        _ => panic!("unknown intrinsic: {}", interner::resolve(name)),
    }
}
```

---

## 6. Intrinsic Name → EXRAIL Command Mapping

### 6.1 Pin I/O Intrinsics (MVP Priority 1)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("on")]` | `pin.on()` | `SET(vpin)` |
| `#[intrinsic("off")]` | `pin.off()` | `RESET(vpin)` |
| `#[intrinsic("write")]` | `pin.write(val)` | `WRITE(vpin, val)` |
| `#[intrinsic("pwm")]` | `pin.pwm(val)` | `PWM(vpin, val)` |

### 6.2 Sensor Intrinsics (MVP Priority 1)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("sensor_active")]` | `sensor.active` (condition) | `IF(vpin)` / `IFNOT(vpin)` |
| `#[intrinsic("wait_sensor")]` | `sensor.wait_until_active()` | `AT(vpin)` |
| `#[intrinsic("wait_inactive")]` | `sensor.wait_until_inactive()` | `SENSOROFF(vpin)` |

### 6.3 Flow Control Intrinsics (MVP Priority 1)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("delay")]` | `delay(ms)` | `DELAY(ms)` |
| `#[intrinsic("delay_random")]` | `delay_random(min, max)` | `DELAYRANDOM(min, max)` |
| `#[intrinsic("done")]` | `done()` | `DONE` |

### 6.4 Turnout Intrinsics (MVP Priority 1)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("throw")]` | `turnout.throw()` | `THROW(id)` |
| `#[intrinsic("close")]` | `turnout.close()` | `CLOSE(id)` |
| `#[intrinsic("toggle")]` | `turnout.toggle()` | `TOGGLE_TURNOUT(id)` |

### 6.5 Signal Intrinsics (MVP Priority 1)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("signal_red")]` | `signal.red()` | `RED(id)` |
| `#[intrinsic("signal_amber")]` | `signal.amber()` | `AMBER(id)` |
| `#[intrinsic("signal_green")]` | `signal.green()` | `GREEN(id)` |

### 6.6 Servo Intrinsics (MVP Priority 1)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("servo_set")]` | `servo.set(pos)` | `SERVO(vpin, pos)` |
| `#[intrinsic("servo_move")]` | `servo.move(pos, dur)` | `SERVO2(vpin, pos, dur)` |

### 6.7 Power/Display Intrinsics (MVP Priority 2)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("power_on")]` | `power.on()` | `POWERON` |
| `#[intrinsic("power_off")]` | `power.off()` | `POWEROFF` |
| `#[intrinsic("print")]` | `print(msg)` | `PRINT(msg)` |
| `#[intrinsic("println")]` | `println(msg)` | `PRINTLN(msg)` |

### 6.8 Locomotive Intrinsics (deferred)

| Attribute | Rail Usage | EXRAIL Output |
|-----------|-----------|---------------|
| `#[intrinsic("set_speed")]` | `loco.speed(n)` | `SPEED(n)` |
| `#[intrinsic("stop")]` | `loco.stop()` | `STOP` |
| `#[intrinsic("estop")]` | `loco.estop()` | `ESTOP` |

---

## 7. Standard Library Pattern

Intrinsic procs are NOT user-written. They live in a Rail stdlib module (e.g. `std/rail.rail`) that ships with the compiler:

```rail
// std/rail.rail — built-in Rail standard library
// These procs are parsed and resolved normally, but the
// #[intrinsic] attribute tells the codegen to emit EXRAIL
// commands directly instead of generating sequence CALLs.

#[intrinsic("on")]
proc pin_on(pin: Int) { }

#[intrinsic("off")]
proc pin_off(pin: Int) { }

#[intrinsic("delay")]
proc delay(ms: Int) { }

#[intrinsic("print")]
proc print(msg: String) { }
```

The compiler's standard library path is baked in (or configurable). The `#[intrinsic]` attribute at the proc definition site is what the codegen backend checks — the user never writes `#[intrinsic]` themselves. They just call `pin_on(22)` normally, and since `pin_on` resolved to the stdlib intrinsic proc, the codegen emits `SET(22)` instead of `CALL(seq_id)`.

---

## 8. Files Modified

| File | Change |
|------|--------|
| `rail-core/src/lexer.rs` | Add `Hash`, `LeftBracket`, `RightBracket` tokens |
| `rail-core/src/ast.rs` | Add `Attribute` struct, `ProcDef.attributes` field, `ProcDef::new(..., attrs)` param, `ProcDef::intrinsic_name()` |
| `rail-core/src/parser/proc.rs` | Add `attribute_parser()`, fold into `proc_def_parser` |
| `rail-core/src/parser/mod.rs` | Optionally pub export attribute-related items |
| `rail-core/src/semantic/resolution.rs` | Extract `#[intrinsic]` in `resolve_proc`, store typed `DefKind::Intrinsic` |
| `rail-core/src/semantic/ir.rs` | Add `DefKind::Intrinsic(Spur)` variant |
| `rail-core/src/semantic/hir.rs` | Add intrinsic tracking to HIR program |
| `rail-core/src/semantic/type_check/check.rs` | Handle `DefKind::Intrinsic` in type checking (skip body, record name) |
| `rail-core/src/pretty.rs` | `ProcDef::fmt_with` prints attributes if present |
| `rail-core/src/lib.rs` | Add `pub mod codegen` |

## 9. Open Questions

1. **Lexer token order for `#`**: Logos uses longest-match for regex tokens. Since `#` is a single-char `#[token("#")]`, it shouldn't conflict with `//` comments. Need to verify in tests.

2. **Attribute on non-proc items**: The `Attribute` struct is generic, but currently only `ProcDef` supports it. Composites, bindings, and imports will need their own `attributes` field when they gain attribute support. This is deferred.

3. **Multiple `#[intrinsic]` on one proc**: Should error. The `ProcDef::intrinsic_name()` accessor returns the first one found. A validation pass should reject duplicates.

4. **`pub proc` + `#[intrinsic]`**: Intrinsic procs are always effectively `pub` since they're in the stdlib. The `pub` modifier on an intrinsic proc is redundant but not an error.

---

## 10. Sources

- **rustc `#[rustc_intrinsic]`**: `rustc_attr_parsing::attributes::rustc_internal::RustcIntrinsicParser` — a `NoArgsAttributeParser` that produces `AttributeKind::RustcIntrinsic`. Rail diverges: our intrinsic takes an argument (`#[intrinsic("name")]`).
  Source: https://doc.rust-lang.org/beta/nightly-rustc/rustc_attr_parsing/attributes/rustc_internal/struct.RustcIntrinsicParser.html

- **rustc attribute architecture**: `rustc_attr_parsing` crate docs — separation of data structures (`rustc_hir::attrs`) from parsing (`rustc_attr_parsing`) from validation (`rustc_passes::check_attr`). Rail adopts the same separation at a smaller scale.
  Source: https://doc.rust-lang.org/nightly/nightly-rustc/rustc_attr_parsing/index.html

- **EXRAIL command reference**: `docs/EXRAIL_COMMANDS.md` — full intrinsic→EXRAIL mapping with MVP priorities
  Source: `/home/pontes/rail/docs/EXRAIL_COMMANDS.md`

- **Rail AST (current)**: `rail-core/src/ast.rs` — `ProcDef` struct at line 494, 832 lines total
  Source: `/home/pontes/rail/rail-core/src/ast.rs`

- **Rail proc parser (current)**: `rail-core/src/parser/proc.rs` — 97 lines, chumsky combinator chain
  Source: `/home/pontes/rail/rail-core/src/parser/proc.rs`

- **Rail name resolution**: `rail-core/src/semantic/resolution.rs` — `resolve_proc` at line 515, `ResolvedDef` enum, `DefKind` integration
  Source: `/home/pontes/rail/rail-core/src/semantic/resolution.rs`

- **Rail HIR types**: `rail-core/src/semantic/hir.rs` — `HirProgram`, `HirProcDef`, `HirExprKind`
  Source: `/home/pontes/rail/rail-core/src/semantic/hir.rs`

- **Phase 12 plan**: `.planning/phases/phase-12/PLAN.md` — Steps 2-4 specifically cover attribute research, parser, and resolution/HIR threading
  Source: `/home/pontes/rail/.planning/phases/phase-12/PLAN.md`

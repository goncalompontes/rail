# Plan: Intrinsic Emission Wiring

**Phase:** 18
**Created:** 2026-07-04
**Status:** planned
**Workflow:** standard

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | Prelude architecture | Wave 1: prelude embedded `&str`, `parse_string()`, `register_virtual_module()` |
| D-02 | ExrailIntrinsic variants — no embedded Operands | Wave 3: remove Operand from non-Define variants, change `lower()` to accept `&[Value]` |
| D-03 | Spur in AST, mapping in session.rs | Wave 2: `ProcDef.intrinsic: Option<Spur>`; Wave 3: `ProcData.intrinsic: Option<Spur>`; Wave 4: `from_name()` mapping in session.rs |
| D-04 | Parameter types | Prelude uses `Int` params for all intrinsic procs |
| D-04a | Error handling | Wave 4: unknown intrinsic name → `CompileError` with span |
| D-05 | Full set (12 intrinsics) | Wave 1: prelude defines all 12 |

## Execution Strategy

- Bottom-up: infrastructure → AST → intrinsic enum → session wiring → integration
- Each wave compiles independently (partial but builds)
- Wave 4 is the critical glue that connects everything
- Wave 5 is the validation gate

## Infrastructure Already Built (Phase 17)

- `ExrailIntrinsic` enum with 12 variants
- `Operand` type (to be de-emphasized — kept only for `Define`)
- `Op::IntrinsicCall { intrinsic, args }` in MIR `Op` enum
- `lower_program()` in `codegen/exrail/lower.rs` with `flatten_block` handling `Op::IntrinsicCall`
- DCE pass treating `Op::IntrinsicCall` as side-effect
- `CallGraph::build` and `inline_const_calls` unchanged (IntrinsicCall is terminal)

## Key Design Decisions for Implementation

### D-01: Prelude Architecture
- Prelude is an embedded `&str` constant in `rail-core` (no `.rail` files on disk)
- Injected as a virtual module via `register_virtual_module()` on `Resolver`
- New `parse_string()` function in `import_loader.rs` to parse from `&str`
- Contains ALL 12 intrinsic proc definitions with `#[intrinsic(...)]` attributes

### D-02: ExrailIntrinsic — No Embedded Operands
- Remove `Operand` from non-Define variants (they become pure tags)
- `lower()` takes `&[Value]` as a parameter — call-site args flow directly to codegen
- `ExrailIntrinsic::from_name(spur)` maps interned name → variant

### D-03: Dependency Layering — Spur in AST, Mapping in session.rs
- `ProcDef.intrinsic: Option<Spur>` — just the interned string name
- `ProcData.intrinsic: Option<Spur>` — threaded through checker
- Actual `Spur → ExrailIntrinsic` mapping happens in `session.rs` after type checking, before MIR lowering
- Mapping step validates names and returns `CompileError` for unknown intrinsic names

### D-04: Parameter Types
- All intrinsic procs use `Int` parameters

## Waves

---

### Wave 1: Lexer + Prelude Infrastructure

**Files modified:** `rail-core/src/lexer.rs`, `rail-core/src/semantic/import_loader.rs`, `rail-core/src/semantic/resolver.rs`

#### 1a — Add attribute tokens to lexer
**File:** `rail-core/src/lexer.rs`

Add three new token variants to the `Token` enum:
```rust
#[token("#")]
Pound,
#[token("[")]
LeftBracket,
#[token("]")]
RightBracket,
```

#### 1b — Add `parse_string()` to import_loader
**File:** `rail-core/src/semantic/import_loader.rs`

After `parse_file()`, add:
```rust
/// Parse a Rail program from string content (not from disk).
///
/// Used for injecting virtual modules like the prelude.
pub(crate) fn parse_string<'ast>(
    source: &str,
    arena: &'ast Bump,
) -> Result<&'ast Program<'ast>, ResolutionError> {
    let stream = lexer::token_stream(source);
    let mut state = ParseState::new(arena);
    let res = parser::program::program_parser()
        .parse_with_state(stream, &mut state)
        .into_result();
    res.map_err(|diags| {
        let diag = diags.into_iter().next();
        let (msg, span) = diag
            .as_ref()
            .map_or_else(|| ("unknown parse error".into(), None), |d| (d.to_string(), Some(d.span())));
        ResolutionError {
            kind: ResolutionErrorKind::ParseError(msg, span.copied()),
            span: SimpleSpan::new((), 0..0),
        }
    })
}
```
(This is essentially `parse_file()` but reads from a `&str` instead of `File::open()`.)

#### 1c — Add `register_virtual_module()` to Resolver
**File:** `rail-core/src/semantic/resolver.rs`

Add method to `Resolver`:
```rust
/// Register a virtual module (parsed from string, not from disk).
///
/// The module is keyed as `PathBuf("{name}.rail")` so that `import prelude`
/// resolves to it. The module's exports become available for import.
pub fn register_virtual_module(
    &mut self,
    name: &str,
    program: &'bump Program<'bump>,
) {
    let rel_path: PathBuf = format!("{name}.rail").into();
    let export_defs = Self::collect_export_defs(program);
    let exports = export_defs.keys().copied().collect();
    self.modules.insert(
        rel_path,
        ModuleData {
            program,
            exports,
            export_defs,
        },
    );
}
```

**Verify:** `cargo check -p rail-core` compiles.

---

### Wave 2: AST `intrinsic` Field + Attribute Parsing

**Files modified:** `rail-core/src/ast.rs`, `rail-core/src/parser/proc.rs`, `rail-core/src/pretty/mod.rs`

#### 2a — Add `intrinsic` field to `ProcDef`
**File:** `rail-core/src/ast.rs`

1. Add field to `ProcDef` struct:
   ```rust
   pub struct ProcDef<'bump, S = SimpleSpan> {
       pub public: Visibility,
       pub name: Ident<S>,
       pub params: &'bump [Param<'bump, S>],
       pub ret_ty: Option<Type<'bump, S>>,
       pub body: &'bump Block<'bump, S>,
       pub span: S,
       pub id: NodeId,
       /// If this proc is an EXRAIL intrinsic, the interned name
       /// (e.g. "Throw", "Fwd", "Delay"). Resolved after type checking
       /// by `ExrailIntrinsic::from_name()`.
       pub intrinsic: Option<Spur>,
   }
   ```

2. Update `ProcDef::new()` — add `intrinsic: Option<Spur>` parameter:
   ```rust
   pub fn new(
       arena: &'bump Bump,
       public: Visibility,
       name: Ident<S>,
       params: &'bump [Param<'bump, S>],
       ret_ty: Option<Type<'bump, S>>,
       body: &'bump Block<'bump, S>,
       span: S,
       id: NodeId,
       intrinsic: Option<Spur>,
   ) -> &'bump Self {
       arena.alloc(ProcDef {
           public,
           name,
           params,
           ret_ty,
           body,
           span,
           id,
           intrinsic,
       })
   }
   ```

3. Add `use lasso::Spur;` import if not already present.

#### 2b — Update all `ProcDef::new()` call sites
**Files:** `rail-core/src/parser/proc.rs`, `rail-core/src/pretty/mod.rs`

- `parser/proc.rs` line 73: add `None` for the new `intrinsic` parameter (when no attribute is present)
- `pretty/mod.rs` (~19 call sites): add `None` for the new parameter

#### 2c — Parse `#[intrinsic(Ident)]` attribute in parser
**File:** `rail-core/src/parser/proc.rs`

Before the `opt_pub` / `proc` keyword chain, add an optional attribute parser:

```rust
// Parse optional #[intrinsic(Name)] attribute
let opt_intrinsic = just(Token::Pound)
    .ignore_then(just(Token::LeftBracket))
    .ignore_then(just(Token::Intrinsic))
    .ignore_then(just(Token::LeftParen))
    .then(ident_parser())
    .then_ignore(just(Token::RightParen))
    .then_ignore(just(Token::RightBracket))
    .or_not()
    .map(|opt| opt.map(|(_, ident)| ident.name));
```

This parses: `#` `[` `intrinsic` `(` `Ident` `)` `]` → `Option<Spur>` with the interned name.

Wire into the `proc_def_parser` chain:
```rust
opt_intrinsic
    .then(opt_pub)
    .then_ignore(just(Token::Proc))
    .then(ident_parser())
    // ... rest of existing chain ...
    .map_with(
        |((((opt_intrinsic, public), name), params), ret_ty), body| {
            ProcDef::new(arena, public, name, params, ret_ty, body, span, id, opt_intrinsic)
        },
    )
```

Note: This requires adding `Token::Intrinsic` to the lexer as a keyword token:
```rust
#[token("intrinsic")]
Intrinsic,
```
(This is parsed only in attribute position — not reserved as a general keyword.)

**Verify:** `cargo check -p rail-core` compiles. Tests in `pretty/mod.rs` pass with `None` intrinsic.

---

### Wave 3: ExrailIntrinsic Refactor

**Files modified:** `rail-core/src/optimizer/intrinsic.rs`, `rail-core/src/optimizer/mir.rs`, `rail-core/src/codegen/exrail/lower.rs`

#### 3a — Remove `Operand` from variants (keep on `Define` only)
**File:** `rail-core/src/optimizer/intrinsic.rs`

```rust
pub enum ExrailIntrinsic {
    // Layout definitions (compile-time declarations)
    Define(ExrailDefinition),

    // Turnout operations (pure tags — args come from call site)
    Throw,
    Close,
    Toggle,

    // Loco operations
    Fwd,
    Rev,
    Speed,     // note: still logically takes 2 args, but no Operand field

    // Signal operations
    Red,
    Green,
    Amber,

    // Output operations
    Set,
    Reset,

    // Timing
    Delay,
}
```

The `Operand` struct can remain for `ExrailDefinition` fields and for backward compatibility during transition. It will be removed in a follow-up if no longer needed.

#### 3b — Add `from_name()` for string → variant mapping
**File:** `rail-core/src/optimizer/intrinsic.rs`

```rust
impl ExrailIntrinsic {
    /// Map an interned intrinsic name to the corresponding variant.
    ///
    /// Returns `None` if the name is not a known intrinsic.
    #[must_use]
    pub fn from_name(spur: Spur) -> Option<Self> {
        let name = crate::interner::resolve(spur);
        match name {
            "Throw" => Some(Self::Throw),
            "Close" => Some(Self::Close),
            "Toggle" => Some(Self::Toggle),
            "Fwd" => Some(Self::Fwd),
            "Rev" => Some(Self::Rev),
            "Speed" => Some(Self::Speed),
            "Red" => Some(Self::Red),
            "Green" => Some(Self::Green),
            "Amber" => Some(Self::Amber),
            "Set" => Some(Self::Set),
            "Reset" => Some(Self::Reset),
            "Delay" => Some(Self::Delay),
            _ => None,
        }
    }
}
```

Note: `Define` is not in this mapping — it is handled differently (composite definitions, not callable).

#### 3c — Change `lower()` signature to accept `&[Value]`
**File:** `rail-core/src/optimizer/intrinsic.rs`

Change from:
```rust
pub fn lower(&self) -> Vec<Inst>
```
To:
```rust
pub fn lower(&self, args: &[Value<'_>]) -> Vec<Inst>
```

Update each arm to extract args by position:
```rust
ExrailIntrinsic::Throw => {
    let turnout_id = args.first().and_then(|v| match v {
        Value::Const(Literal::Int(n)) => Some(TurnoutId::from(*n as u32)),
        _ => None,
    }).unwrap_or(TurnoutId::from(0));
    vec![Inst::Throw(turnout_id)]
}
// ... similar for other variants ...
ExrailIntrinsic::Speed => {
    let loco_id = args.first().and_then(|v| match v {
        Value::Const(Literal::Int(n)) => Some(LocoId::from(*n as u32)),
        _ => None,
    }).unwrap_or(LocoId::from(0));
    let speed = args.get(1).and_then(|v| match v {
        Value::Const(Literal::Int(n)) => Some(SpeedValue::from(*n as u8)),
        _ => None,
    }).unwrap_or(SpeedValue::from(0));
    vec![Inst::Speed(loco_id, speed)]
}
ExrailIntrinsic::Delay => {
    let ms = args.first().and_then(|v| match v {
        Value::Const(Literal::Int(n)) => Some(*n as u32),
        _ => None,
    }).unwrap_or(0);
    vec![Inst::Delay(ms)]
}
```

`Define(_)` still produces `vec![]` (handled by `extract_definitions` in the lowering pass).

#### 3d — Update call sites in `mir.rs` and `lower.rs`
**File:** `rail-core/src/optimizer/mir.rs`

In `lower_proc_data`, when a proc has an intrinsic name → variant mapping, the MIR builder emits `Op::IntrinsicCall` instead of `Op::Call`. This is handled in Wave 4 (session.rs orchestration) since the mapping is done there.

But `MirLower` itself doesn't need changes — it already has the `IntrinsicCall` op and emitting it is fine. The call handler in `lower_expr` already handles `HirExprKind::Call` → `Op::Call`. We need a separate mechanism for whether to emit `Op::Call` vs `Op::IntrinsicCall`.

**Design decision:** Instead of modifying `MirLower` to do name-based matching (which is fragile), the session will pass an `intrinsic_names: HashSet<Spur>` to `MirLower`. When `lower_expr` sees a `Call` to a callee whose name is in this set, it emits `Op::IntrinsicCall { intrinsic: ..., args }` instead of `Op::Call { callee, args }`.

This requires:
```rust
pub struct MirLower<'tcx> {
    next_temp: u32,
    locals: HashMap<Spur, TempId>,
    binding_ids: slotmap::SlotMap<ProcId, ()>,
    /// Set of intrinsic proc names — calls to these emit IntrinsicCall instead of Call.
    intrinsic_names: Option<HashSet<Spur>>,
    _phantom: std::marker::PhantomData<&'tcx ()>,
}
```

And in `lower_expr`'s Call handler (around line 309):
```rust
HirExprKind::Call { callee, args } => {
    let callee_name = callee; // Spur
    let arg_vals: Vec<Value<'tcx>> = args
        .iter()
        .map(|a| self.lower_expr(a, cfg, current_block))
        .collect::<Result<Vec<_>, _>>()?;
    
    // Check if callee is an intrinsic
    if let Some(ref names) = self.intrinsic_names {
        if names.contains(&callee_name) {
            let intrinsic = ...; // resolved later in session
            let dst = self.alloc_temp();
            cfg.blocks[*current_block].instructions.push(Instruction {
                dst,
                op: Op::IntrinsicCall {
                    intrinsic: ...,
                    args: arg_vals,
                },
            });
            return Ok(Value::Temp(dst, expr.ty));
        }
    }
    
    // Existing Call handling
    // ...
}
```

Wait — the problem is that `MirLower` doesn't have access to the `ProcId → ExrailIntrinsic` map at this point, only the names. Let me rethink.

**Revised design:** The mapping from intrinsic name to `ExrailIntrinsic` happens AFTER MIR lowering. The MIR builder just marks the call as intrinsic by name. Then in `session.rs`, after MIR lowering, we walk the CFGs and replace `Op::IntrinsicCall` variants that have a placeholder with the actual `ExrailIntrinsic` variant.

**Simpler approach:** The `intrinsic: Option<Spur>` on `ProcData` is available to `MirLower`. When `lower_expr` encounters a call to a proc that has `intrinsic: Some(name)`, it:
1. Looks up the `ProcId` for the callee
2. Checks if the `ProcData` for that ProcId has `intrinsic.is_some()`
3. If so, calls `ExrailIntrinsic::from_name(name)` to get the variant
4. Emits `Op::IntrinsicCall { intrinsic, args }` with the resolved variant

This requires passing the `ProcTable` to `MirLower`.

**Revised design for MirLower:**
```rust
pub struct MirLower<'tcx> {
    next_temp: u32,
    locals: HashMap<Spur, TempId>,
    binding_ids: slotmap::SlotMap<ProcId, ()>,
    /// Procedure table — used to look up intrinsic info.
    proc_table: &'tcx ProcTable<'tcx>,
    _phantom: std::marker::PhantomData<&'tcx ()>,
}
```

In the Call handler:
```rust
HirExprKind::Call { callee, args } => {
    // ... lower args ...
    
    // Check if callee is an intrinsic
    if let HirExprKind::Path(_, callee_name) = &callee.kind {
        if let Some(proc_id) = self.proc_table.by_name.get(callee_name) {
            if let Some(proc_data) = self.proc_table.procs.get(*proc_id) {
                if let Some(intrinsic_name) = proc_data.intrinsic {
                    if let Some(intrinsic) = ExrailIntrinsic::from_name(intrinsic_name) {
                        let dst = self.alloc_temp();
                        cfg.blocks[*current_block].instructions.push(Instruction {
                            dst,
                            op: Op::IntrinsicCall {
                                intrinsic,
                                args: arg_vals,
                            },
                        });
                        return Ok(Value::Temp(dst, expr.ty));
                    }
                }
            }
        }
    }
    
    // Existing Call handling (Op::Call)
    // ...
}
```

This is the cleanest approach. `MirLower` takes the `ProcTable` and does the name→variant lookup at MIR construction time.

**File:** `rail-core/src/codegen/exrail/lower.rs`

Update `intrinsic.lower()` call site in `flatten_block`:
```rust
Op::IntrinsicCall { intrinsic, args } => {
    if !matches!(intrinsic, ExrailIntrinsic::Define(_)) {
        body.extend(intrinsic.lower(args)); // pass args
    }
}
```

**Verify:** `cargo check -p rail-core` compiles.

---

### Wave 4: Session Wiring + Mapping Step

**Files modified:** `rail-core/src/semantic/ir.rs`, `rail-core/src/semantic/checker.rs`, `rail-core/src/semantic/session.rs`, `rail-core/src/optimizer/mir.rs`

#### 4a — Add `intrinsic` to `ProcData`
**File:** `rail-core/src/semantic/ir.rs`

```rust
pub struct ProcData<'tcx> {
    pub name: Spur,
    pub params: Vec<(Spur, Ty<'tcx>)>,
    pub ret_ty: Option<Ty<'tcx>>,
    pub body: HirBlock<'tcx>,
    /// If this proc is an EXRAIL intrinsic, the interned intrinsic name.
    pub intrinsic: Option<Spur>,
}
```

Also add `intrinsic: Option<Spur>` field to the `ProcTable` insert operations that create `ProcData`.

#### 4b — Thread `intrinsic` through checker
**File:** `rail-core/src/semantic/checker.rs`

In `check_proc()`, read `proc.intrinsic` from the AST and pass it to `ProcData`:
```rust
self.proc_table.insert(
    proc.name.name,
    ProcData {
        name: proc.name.name,
        params,
        ret_ty,
        body,
        intrinsic: proc.intrinsic, // new field
    },
);
```

#### 4c — Add `ProcTable` dependency to `MirLower`
**File:** `rail-core/src/optimizer/mir.rs`

1. Add `proc_table: &'tcx ProcTable<'tcx>` field to `MirLower`.
2. Update `new()` to accept `proc_table`.
3. In `lower_expr`'s Call handler, use `proc_table.by_name` and `proc_table.procs` to check for intrinsic.
4. When intrinsic name is found, call `ExrailIntrinsic::from_name()` to get the variant and emit `Op::IntrinsicCall`.

Also need to import `ExrailIntrinsic`:
```rust
use crate::optimizer::intrinsic::ExrailIntrinsic;
```

#### 4d — Create prelude source constant
**File:** `rail-core/src/semantic/session.rs`

Add the prelude as an embedded `&str` constant:
```rust
/// Embedded prelude defining all EXRAIL intrinsic procedures.
///
/// Each intrinsic proc is annotated with `#[intrinsic(Name)]` and takes
/// `Int` parameters. The prelude is injected as a virtual module named
/// "prelude" during compilation.
const PRELUDE_SOURCE: &str = r#"
#[intrinsic(Throw)] pub proc throw(turnout: Int) {}
#[intrinsic(Close)] pub proc close(turnout: Int) {}
#[intrinsic(Toggle)] pub proc toggle(turnout: Int) {}
#[intrinsic(Fwd)] pub proc fwd(loco: Int) {}
#[intrinsic(Rev)] pub proc rev(loco: Int) {}
#[intrinsic(Speed)] pub proc speed(loco: Int, speed: Int) {}
#[intrinsic(Red)] pub proc red(signal: Int) {}
#[intrinsic(Green)] pub proc green(signal: Int) {}
#[intrinsic(Amber)] pub proc amber(signal: Int) {}
#[intrinsic(Set)] pub proc set(output: Int) {}
#[intrinsic(Reset)] pub proc reset(output: Int) {}
#[intrinsic(Delay)] pub proc delay(ms: Int) {}
"#;
```

#### 4e — Wire session.rs compilation pipeline
**File:** `rail-core/src/semantic/session.rs`

Update `Session::compile()` to:
1. Parse the main file as before
2. Parse the prelude string via `parse_string()`
3. Create `Resolver`, register prelude as a virtual module
4. Resolve the main program (prelude names now resolvable via `import prelude`)
5. Type check (intrinsic field threads through to `ProcData`)
6. Create `MirLower` with `ProcTable` (intrinsic→variant lookup happens inside MIR lowering)
7. Lower HIR to MIR (intrinsic calls become `Op::IntrinsicCall`)
8. Run MIR optimization passes
9. Lower to EXRAIL via `lower_program()`
10. Return `ExrailProgram`

The updated `compile()` signature:
```rust
pub fn compile_to_exrail<'bump>(
    &mut self,
    source_dir: &Path,
    arena: &'bump Bump,
) -> Result<ExrailProgram, CompileError<'bump>> {
    // 1. Parse main file
    let main_path = source_dir.join("main.rail");
    let program = resolution::parse_file(&main_path, arena)
        .map_err(|e| CompileError::Resolution(vec![e]))?;

    // 2. Parse prelude
    let prelude_program = import_loader::parse_string(PRELUDE_SOURCE, arena)
        .map_err(|e| CompileError::Resolution(vec![e]))?;

    // 3. Resolver with prelude injected
    let mut resolver = Resolver::new();
    resolver.register_virtual_module("prelude", prelude_program);
    let (resolutions, mut modules, errors, typed_defs) =
        resolver.resolve(program, source_dir, arena);

    if !errors.is_empty() {
        return Err(CompileError::Resolution(errors));
    }

    // Insert main program into modules
    modules.insert(
        main_path,
        resolution::ModuleData {
            program,
            exports: HashSet::new(),
            export_defs: HashMap::new(),
        },
    );

    // 4. Type checking
    let type_checker = TypeChecker::new(&resolutions, &modules, arena, &typed_defs);
    let (type_errors, hir) = type_checker.check_program(program);
    if !type_errors.is_empty() {
        return Err(CompileError::TypeCheck(type_errors));
    }

    // 5. MIR lowering (intrinsic→variant lookup is integrated)
    let mut mir_lower = MirLower::new(&hir.proc_table);
    let mir = mir_lower.lower_program(&hir)?;

    // 6. MIR optimization
    let mir = optimize(mir)?;

    // 7. EXRAIL codegen
    let exrail = lower_program(&mir);

    Ok(exrail)
}
```

#### 4f — Update `MirLower::new()` and `lower_program()` signature
**File:** `rail-core/src/optimizer/mir.rs`

```rust
impl<'tcx> MirLower<'tcx> {
    pub fn new(proc_table: &'tcx ProcTable<'tcx>) -> Self {
        MirLower {
            next_temp: 0,
            locals: HashMap::new(),
            binding_ids: SlotMap::with_key(),
            proc_table,
            _phantom: std::marker::PhantomData,
        }
    }
}
```

Update `lower_program` to accept `&HirProgram` and use `proc_table`:
```rust
pub fn lower_program(
    &mut self,
    hir: &HirProgram<'tcx>,
) -> Result<MirProgram<'tcx>, LowerError> {
    // ...
}
```

**Verify:** `cargo check -p rail-core` compiles.

---

### Wave 5: Integration Test + Clippy

**Files created:** `rail-core/tests/intrinsic_smoke.rs` or inline tests

#### 5a — End-to-end test
Use the existing test infrastructure pattern from `resolver.rs` tests:

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn prelude_import_throw_intrinsic() {
        // Source: imports prelude, calls throw()
        let source = r#"
            import prelude::*
            proc main() {
                throw(1);
            }
        "#;

        // Compile → MIR → ExrailProgram
        // Verify output contains Inst::Throw(TurnoutId(1))
    }

    #[test]
    fn prelude_import_all_intrinsics() {
        // Test that all 12 intrinsics are callable
    }

    #[test]
    fn unknown_intrinsic_errors() {
        // Test that #[intrinsic(Unknown)] produces a compile error
    }

    #[test]
    fn full_program_with_multiple_intrinsics() {
        // Define turnout, call throw/close, delay
        // Verify ExrailProgram has expected sequences
    }
}
```

#### 5b — Clippy
```bash
cargo clippy -p rail-core --all-targets -- -D warnings
```

**Verify:** `cargo test -p rail-core` passes. `cargo clippy` clean.

---

## Wave Dependency Graph

```
Wave 1 (lexer + infrastructure) ──────────────────┐
                                                   ↓
Wave 2 (AST intrinsic field + attribute parser) ──→ Wave 4 (session.rs wiring)
                                                   ↑
Wave 3 (ExrailIntrinsic refactor) ─────────────────┘
                                                   ↓
                                            Wave 5 (tests + clippy)

Wave 4 also feeds back into Wave 3 updates (call sites in mir.rs, lower.rs)
```

Waves 1, 2, and 3 can be built independently (no cross-dependencies). Wave 4 depends on all three. Wave 5 depends on Wave 4.

## Files Modified

| File | Wave | Change |
|------|------|--------|
| `lexer.rs` | W1 | Add `Pound`, `LeftBracket`, `RightBracket`, `Intrinsic` tokens |
| `import_loader.rs` | W1 | Add `parse_string()` |
| `resolver.rs` | W1 | Add `register_virtual_module()` |
| `ast.rs` | W2 | Add `intrinsic: Option<Spur>` to `ProcDef` + `new()` param |
| `parser/proc.rs` | W2 | Parse `#[intrinsic(Ident)]` attribute |
| `pretty/mod.rs` | W2 | Update ~19 `ProcDef::new()` call sites |
| `optimizer/intrinsic.rs` | W3 | Remove Operand from non-Define variants, add `from_name()`, change `lower()` to take `&[Value]` |
| `optimizer/mir.rs` | W3+4 | Add `proc_table` to `MirLower`, emit `IntrinsicCall` in call handler |
| `codegen/exrail/lower.rs` | W3 | Update `intrinsic.lower()` → `intrinsic.lower(args)` |
| `semantic/ir.rs` | W4 | Add `intrinsic: Option<Spur>` to `ProcData` |
| `semantic/checker.rs` | W4 | Thread `proc.intrinsic` to `ProcData` |
| `semantic/session.rs` | W4 | Prelude constant, `compile_to_exrail()`, wiring |
| `tests/intrinsic_smoke.rs` | W5 | Integration tests |

## Verification Gates

1. `cargo check -p rail-core` compiles after each wave
2. `cargo test -p rail-core` passes all tests (Wave 5)
3. `cargo clippy -p rail-core --all-targets -- -D warnings` clean (Wave 5)
4. End-to-end test: prelude import → call intrinsic → verify ExrailProgram output

## Test Plan

| Test | Type | Wave | What It Verifies |
|------|------|------|-----------------|
| Prelude parse | Unit | W5 | `parse_string()` produces valid `Program` |
| Prelude resolve | Unit | W5 | Virtual module names resolve via import |
| Intrinsic name mapping | Unit | W5 | `from_name()` maps strings to variants |
| Unknown intrinsic error | Unit | W5 | Invalid intrinsic name → compile error |
| Single intrinsic call | Integration | W5 | `throw(1)` → `Inst::Throw(TurnoutId(1))` |
| All 12 intrinsics | Integration | W5 | Each intrinsic produces expected instruction |
| Full program | Integration | W5 | Definitions + sequences + intrinsics |

## Rollback

All changes are additive (new fields, new functions, new constants). No existing functionality is removed during this phase. The `Operand` struct is kept in the codebase but no longer used by non-Define variants.

If the prelude injection causes issues:
1. Remove the `register_virtual_module` call in `session.rs`
2. Remove `compile_to_exrail()` — fall back to existing `compile()` API
3. Tests that depend on intrinsics will fail, but everything else passes

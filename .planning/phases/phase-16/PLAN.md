# Plan: Intrinsic System — annotated procs + IntrinsicKind storage bank

**Phase:** 16
**Created:** 2026-07-03
**Status:** planned

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | IntrinsicKind variants (19) | Wave 1 creates the enum; Wave 6 tests all variants |
| D-02 | Annotation syntax `@intrinsic("name")` | Wave 2: lexer `@` token + parser combinator |
| D-03 | Storage: ProcData.intrinsic | Wave 3: ProcData.intrinsic field + checker threading |
| D-04 | MIR Op::Intrinsic variant | Wave 4: Op enum + visit/fold/MirVerify/result_type updates |
| D-05 | DCE side-effect preservation | Wave 5: has_side_effects delegates to IntrinsicKind |

## Overview

Add an intrinsic system to the Rail compiler: annotated procedures marked `@intrinsic("name")` are recognized during type checking and lowered to `Op::Intrinsic` in MIR instead of `Op::Call`. Nineteen intrinsic variants covering pin I/O, signals, turnouts, sensors, timing, and DCC loco control provide the first pass. Dead code elimination correctly preserves or eliminates intrinsics based on their side-effect status.

## Requirements

1. `@intrinsic("pin_on")` annotation syntax parses and attaches the intrinsic name to `ProcDef`
2. `IntrinsicKind` enum (19 variants) with name(), has_side_effects(), exrail_command() methods
3. ProcData carries `intrinsic: Option<IntrinsicKind>` threaded through checker
4. `Op::Intrinsic { kind, args }` MIR variant — lowered from Call when callee is an intrinsic
5. DCE preserves side-effecting intrinsics; eliminates pure intrinsics when unused
6. MirVerify handles Op::Intrinsic (result_type, check_temp_defined, op match)
7. `cargo check`, `cargo test`, `cargo clippy` all pass

## Architecture Changes

- **New file:** `rail-core/src/intrinsic.rs` — IntrinsicKind enum (19 variants), from_name(), name(), has_side_effects(), exrail_command(), return_type() methods
- **Modified:** `rail-core/src/lib.rs` — add `pub mod intrinsic;`
- **Modified:** `rail-core/src/lexer.rs` — add `#[token("@")] At` token variant
- **Modified:** `rail-core/src/ast.rs` — add `intrinsic: Option<Spur>` to ProcDef, update ProcDef::new
- **Modified:** `rail-core/src/parser/proc.rs` — add `@intrinsic("name")` annotation combinator before opt_pub
- **Modified:** `rail-core/src/semantic/ir.rs` — add `intrinsic: Option<IntrinsicKind>` to ProcData
- **Modified:** `rail-core/src/semantic/checker.rs` — thread intrinsic annotation from AST ProcDef to ProcData
- **Modified:** `rail-core/src/optimizer/types.rs` — add `Op::Intrinsic { kind, args }`, update result_type()
- **Modified:** `rail-core/src/optimizer/passes/visit.rs` — handle Op::Intrinsic in walk_operands / walk_operands_mut
- **Modified:** `rail-core/src/optimizer/passes/fold.rs` — Op::Intrinsic handled by walk_operands_mut (no-op change, but variant must compile)
- **Modified:** `rail-core/src/optimizer/mir.rs` — MirLower gets `intrinsic_map: HashMap<ProcId, IntrinsicKind>`, built during lower(), used in lower_expr for Call→Intrinsic; MirVerify handles Op::Intrinsic
- **Modified:** `rail-core/src/optimizer/passes/dce.rs` — add `Op::Intrinsic { kind, .. }` to the side_effect check

## Waves

### Wave 1 — IntrinsicKind enum + intrinsic module

**Files:** `rail-core/src/intrinsic.rs` (NEW), `rail-core/src/lib.rs`
**Trace:** D-01 (19 variants), D-03 (methods)

Create the IntrinsicKind enum and its associated module:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicKind {
    PinOn,
    PinOff,
    Wait,
    SignalRed,
    SignalAmber,
    SignalGreen,
    SignalIsRed,
    SignalIsAmber,
    SignalIsGreen,
    TurnoutThrow,
    TurnoutClose,
    TurnoutIsThrown,
    TurnoutIsClosed,
    SensorActive,
    SensorNotActive,
    LocoSpeed,
    LocoFwd,
    LocoRev,
    LocoStop,
}
```

Implement methods:

| Method | Signature | Behavior |
|--------|-----------|----------|
| `from_name(name: &str) -> Option<Self>` | `"pin_on"` → `Some(PinOn)`, etc. | Snake_case lookup matching the annotation string |
| `name(&self) -> &'static str` | `PinOn → "pin_on"` | The annotation identifier |
| `has_side_effects(&self) -> bool` | See D-01 table | True for SET/RESET/DELAY/SPEED etc.; False for IF*/IF* query variants |
| `exrail_command(&self) -> &'static str` | `PinOn → "SET"` | The EXRAIL command name |
| `return_type_name(&self) -> &'static str` | `"Bool"` or `"Unit"` | Return type for MIR result_type() |

Add `pub mod intrinsic;` to `rail-core/src/lib.rs`.

Write unit tests:
- `test_from_name_all_variants` — each variant round-trips through from_name/name
- `test_has_side_effects_signal_true` — PinOn, PinOff, Wait, SignalRed, SignalAmber, SignalGreen, TurnoutThrow, TurnoutClose, LocoSpeed, LocoFwd, LocoRev, LocoStop return true
- `test_has_side_effects_query_false` — SignalIsRed, SignalIsAmber, SignalIsGreen, TurnoutIsThrown, TurnoutIsClosed, SensorActive, SensorNotActive return false
- `test_exrail_command_values` — verify EXRAIL strings (SET, RESET, DELAY, RED, AMBER, GREEN, IFRED, IFAMBER, IFGREEN, THROW, CLOSE, IFTHROWN, IFCLOSED, IF, IFNOT, SPEED, FWD, REV, STOP)

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

### Wave 2 — Lexer + Parser: `@intrinsic("name")` annotation

**Files:** `rail-core/src/lexer.rs`, `rail-core/src/ast.rs`, `rail-core/src/parser/proc.rs`
**Trace:** D-02 (syntax), D-03 (ProcDef field)

#### 2a — Lexer: Add `@` token

In `rail-core/src/lexer.rs`, add to the `Token` enum:
```rust
#[token("@")]
At,
```

#### 2b — AST: Add `intrinsic` field to ProcDef

In `rail-core/src/ast.rs`, add to `ProcDef`:
```rust
pub struct ProcDef<'bump, S = SimpleSpan> {
    pub public: Visibility,
    pub name: Ident<S>,
    pub params: &'bump [Param<'bump, S>],
    pub ret_ty: Option<Type<'bump, S>>,
    pub body: &'bump Block<'bump, S>,
    pub span: S,
    pub id: NodeId,
    /// If this procedure is an intrinsic, the annotation name (e.g. "pin_on").
    /// Populated by the parser from `@intrinsic("name")`.
    pub intrinsic: Option<Spur>,
}
```

Update `ProcDef::new` in the same file to accept the additional `intrinsic: Option<Spur>` parameter. The signature changes from 8 to 9 parameters. Update the body to store the field.

#### 2c — Parser: Add annotation combinator

In `rail-core/src/parser/proc.rs`, modify `proc_def_parser`:

Add an annotation parser before `opt_pub`:
```rust
// Parse optional @intrinsic("name") annotation
let intrinsic = just(Token::At)
    .ignore_then(ident_parser())  // matches "intrinsic"
    .validate(|ident, span, emit| {
        if crate::interner::resolve(ident.name) != "intrinsic" {
            emit(ParseError::expected_input_found(span, ...));
        }
    })
    .ignore_then(parenthesized(just(Token::String).map(|s| crate::interner::intern(s))))
    .or_not();
```

The combinator flow becomes:
```
intrinsic
    .then(opt_pub)
    .then_ignore(just(Token::Proc))
    .then(ident_parser())
    .then(params)
    .then(ret)
    .then(block_parser(expr_parser))
    .map_with(|(((((intrinsic, public), name), params), ret_ty), body), ...| {
        ProcDef::new(arena, public, name, params, ret_ty, body, e.span(), id, intrinsic)
    })
```

Note: The `ident_parser()` after `@` will match any identifier token. The `validate` step checks it equals "intrinsic". For simplicity, we can skip the validate and just parse `@ ident ( string )` — if the ident isn't "intrinsic", name resolution or checking can report. The minimum viable approach: parse `@ ident("...")` and store the tuple `(ident_name: Spur, string_value: Spur)`. But per D-02, the syntax is specifically `@intrinsic("name")` — so we validate.

Simpler approach to avoid needing ParseError in proc.rs: instead of validate, use `just(Token::Intrinsic)` — but that means adding a keyword token. Actually, the simplest: add `Intrinsic` as a keyword token:

```rust
#[token("intrinsic")]
Intrinsic,
```

Then the parser is clean:
```rust
let intrinsic = just(Token::At)
    .ignore_then(just(Token::Intrinsic))
    .ignore_then(parenthesized(just(Token::String).map(|s| crate::interner::intern(s))))
    .or_not();
```

This is the recommended approach — a dedicated keyword adds only 3 lines to the lexer and keeps the parser clean.

**Update ProcDef::new callsites:** Find all callers of `ProcDef::new` (should only be in `proc_def_parser` itself) and update them. Search the codebase — the arena-allocated constructor means all callers go through the parser.

Also update `ProcDef::new` in the `new` method body to handle the new parameter. Note: the current `ProcDef::new` signature is:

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
) -> &'bump Self {
```

Add `intrinsic: Option<Spur>` as the last argument.

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

**Verification details:**
- The annotation parser test: `@intrinsic("pin_on") pub proc set_pin(pin: Int) -> () { }` parses with `proc_def.intrinsic == Some(intern("pin_on"))`
- A proc without annotation: `pub proc normal(x: Int) -> Int { x }` parses with `proc_def.intrinsic == None`

### Wave 3 — Checker: thread intrinsic to ProcData

**Files:** `rail-core/src/semantic/ir.rs`, `rail-core/src/semantic/checker.rs`
**Trace:** D-03 (ProcData.intrinsic), D-01 (IntrinsicKind resolution)

#### 3a — Add intrinsic field to ProcData

In `rail-core/src/semantic/ir.rs`, add to `ProcData`:
```rust
pub struct ProcData<'tcx> {
    pub name: Spur,
    pub params: Vec<(Spur, Ty<'tcx>)>,
    pub ret_ty: Option<Ty<'tcx>>,
    pub body: HirBlock<'tcx>,
    /// If this procedure is annotated with `@intrinsic("name")`,
    /// the resolved IntrinsicKind.
    pub intrinsic: Option<IntrinsicKind>,
}
```

Add the import: `use crate::intrinsic::IntrinsicKind;` at the top of ir.rs.

#### 3b — Thread through checker

In `rail-core/src/semantic/checker.rs`, find `check_proc` (around line 252+). The function builds a `ProcData` and inserts it into `proc_table`. The AST `ProcDef` now has the `intrinsic: Option<Spur>` field.

In the ProcData construction, resolve the Spur name to an IntrinsicKind:
```rust
let intrinsic = proc_def.intrinsic.and_then(|name| {
    let name_str = crate::interner::resolve(name);
    IntrinsicKind::from_name(name_str)
});
```

Pass this `intrinsic` value to the ProcData constructor.

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

**Verification details:**
- A proc annotated `@intrinsic("pin_on")` has `ProcData.intrinsic == Some(IntrinsicKind::PinOn)`
- A normal proc has `ProcData.intrinsic == None`
- An unknown intrinsic name (e.g. `@intrinsic("bogus")`) resolves to `None` (no crash)

### Wave 4 — MIR Op::Intrinsic variant

**Files:** `rail-core/src/optimizer/types.rs`, `rail-core/src/optimizer/passes/visit.rs`, `rail-core/src/optimizer/mir.rs`
**Trace:** D-04 (Op variant), D-05 (side effects)

#### 4a — Add Op::Intrinsic

In `rail-core/src/optimizer/types.rs`, add to the `Op` enum:
```rust
pub enum Op<'tcx> {
    // ... existing variants ...
    /// An intrinsic operation with no runtime call overhead.
    /// Lowered from `HirExprKind::Call` when the callee ProcData
    /// has `intrinsic: Some(kind)`.
    Intrinsic {
        kind: IntrinsicKind,
        args: Vec<Value<'tcx>>,
    },
}
```

Add `use crate::intrinsic::IntrinsicKind;` import.

#### 4b — Update result_type()

In the `result_type()` method, add:
```rust
Op::Intrinsic { .. } => None,
```

This is safe: intrinsics have statically-known result types but we don't have a type arena reference here to construct `Ty` values. The same approach is used for `Op::Call`, `Op::MethodCall`, and `Op::Field`.

#### 4c — Update walk_operands and walk_operands_mut

In `rail-core/src/optimizer/passes/visit.rs`, add to both functions:
```rust
Op::Intrinsic { args, .. } => {
    for arg in args {
        f(arg);
    }
}
```

This matches the pattern used for `Op::Call { args, .. }`.

#### 4d — Update check_temp_defined in MirVerify

In `rail-core/src/optimizer/mir.rs`, in `check_temp_defined`, add:
```rust
Op::Intrinsic { args, .. } => {
    for arg in args {
        if let Value::Temp(id, _) = arg {
            used.push(*id);
        }
    }
}
```

This follows the same pattern as `Op::Call { args, .. }`.

#### 4e — Update verify op match

In the `verify` method of `MirVerify`, add an arm for Op::Intrinsic:
```rust
Op::Intrinsic { args, .. } => {
    for (i, arg) in args.iter().enumerate() {
        if let Value::Temp(_, ty) = arg
            && matches!(*ty, TyKind::Unknown)
        {
            errors.push(format!(
                "block {block_id:?}, instr dst={:?}: Intrinsic arg {i} has Unknown type",
                instr.dst,
            ));
        }
    }
}
```

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

### Wave 5 — MirLower: emit Op::Intrinsic for intrinsic calls

**Files:** `rail-core/src/optimizer/mir.rs`, `rail-core/src/optimizer/passes/dce.rs`
**Trace:** D-04 (lowering), D-05 (DCE)

#### 5a — Add intrinsic_map to MirLower

In `rail-core/src/optimizer/mir.rs`, add a field to `MirLower`:
```rust
pub struct MirLower<'tcx> {
    next_temp: u32,
    locals: HashMap<Spur, TempId>,
    binding_ids: slotmap::SlotMap<ProcId, ()>,
    /// Mapping from ProcId to IntrinsicKind for quick lookup during
    /// expression lowering. Populated at the start of `lower()`.
    intrinsic_map: HashMap<ProcId, IntrinsicKind>,
    _phantom: std::marker::PhantomData<&'tcx ()>,
}
```

Update `MirLower::new()` to initialize `intrinsic_map: HashMap::new()`.

#### 5b — Populate intrinsic_map during lower()

In `MirLower::lower()`, before the proc iteration loop, build the intrinsic map:
```rust
self.intrinsic_map.clear();
for (proc_id, proc_data) in hir.proc_table.iter() {
    if let Some(kind) = proc_data.intrinsic {
        self.intrinsic_map.insert(proc_id, kind);
    }
}
```

#### 5c — Check intrinsic_map in lower_expr for Call

In the `HirExprKind::Call` handler of `lower_expr`, after extracting `callee_id`, check if it's an intrinsic:

```rust
HirExprKind::Call { callee, args } => {
    let callee_id = match &callee.kind {
        HirExprKind::Path(DefKind::Proc(proc_id), _) => *proc_id,
        _ => return Err(LowerError { kind: LowerErrorKind::IndirectCall, span: Some(callee.span) }),
    };

    // Check if this call is to an intrinsic
    if let Some(&kind) = self.intrinsic_map.get(&callee_id) {
        let arg_vals = args.iter()
            .map(|a| self.lower_expr(a, cfg, current_block))
            .collect::<Result<Vec<_>, _>>()?;
        let dst = self.alloc_temp();
        cfg.blocks[*current_block].instructions.push(Instruction {
            dst,
            op: Op::Intrinsic { kind, args: arg_vals },
        });
        return Ok(Value::Temp(dst, expr.ty));
    }

    // Existing Op::Call handling follows...
    let arg_vals = args.iter()
        .map(|a| self.lower_expr(a, cfg, current_block))
        .collect::<Result<Vec<_>, _>>()?;
    let dst = self.alloc_temp();
    cfg.blocks[*current_block].instructions.push(Instruction {
        dst,
        op: Op::Call { callee: callee_id, args: arg_vals },
    });
    Ok(Value::Temp(dst, expr.ty))
}
```

#### 5d — Update DCE side-effect check

In `rail-core/src/optimizer/passes/dce.rs`, update the instruction retention check:

```rust
block.instructions.retain(|instr| {
    let has_side_effect = match &instr.op {
        Op::Call { .. } | Op::MethodCall { .. } => true,
        Op::Intrinsic { kind, .. } => kind.has_side_effects(),
        _ => false,
    };
    let is_used = used.contains(&instr.dst);
    has_side_effect || is_used
});
```

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

**Verification details:**
- An intrinsic call produces `Op::Intrinsic` instead of `Op::Call`
- A normal call still produces `Op::Call`
- Side-effecting intrinsics are preserved by DCE even when unused
- Pure intrinsics are eliminated by DCE when unused

### Wave 6 — Tests + Verification

**Files:** Existing test modules
**Trace:** All D-IDs

Add tests for each layer of the pipeline:

#### 6a — Parser annotation tests
- `test_intrinsic_annotation_parses` — `@intrinsic("pin_on") pub proc ...` → intrinsic == Some
- `test_intrinsic_without_pub` — `@intrinsic("wait") proc ...` → parses
- `test_no_annotation` — `pub proc normal() {}` → intrinsic == None

#### 6b — Checker resolution tests
- `test_intrinsic_annotation_resolved` — parse+check, ProcData.intrinsic == Some(PinOn)
- `test_intrinsic_unknown_name` — unknown name resolves to None (no crash)
- `test_normal_proc_no_intrinsic` — ProcData.intrinsic == None

#### 6c — MIR lowering tests
- `test_intrinsic_call_lowers_to_op_intrinsic` — intrinsic call → Op::Intrinsic
- `test_intrinsic_args_lowered` — args properly threaded
- `test_normal_call_still_op_call` — non-intrinsic call → Op::Call

#### 6d — DCE tests
- `test_dce_preserves_side_effect_intrinsic` — PinOn preserved when unused
- `test_dce_eliminates_pure_intrinsic` — SensorActive eliminated when unused
- `test_dce_preserves_pure_intrinsic_when_used` — pure intrinsic kept when result used

#### 6e — MirVerify tests
- `test_intrinsic_with_unknown_arg` — Unknown arg → error
- `test_intrinsic_valid_args` — valid args pass verification

#### 6f — Full round-trip test
- Source with `@intrinsic("loco_stop") pub proc stop() -> () {}` → parse → check → lower → Op::Intrinsic

**Final verification:**
```bash
cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings
```

## Verification Gates

1. `cargo check -p rail-core` passes for each wave
2. `cargo test -p rail-core` passes for each wave
3. `cargo clippy -p rail-core -- -D warnings` passes for each wave
4. New tests specifically test: annotation parsing, checker threading, MIR lowering, DCE, MirVerify
5. No existing tests regress

## Test Plan

| Category | Test | File Area |
|----------|------|-----------|
| IntrinsicKind | from_name round-trips for all 19 | `intrinsic.rs` |
| IntrinsicKind | has_side_effects per variant | `intrinsic.rs` |
| IntrinsicKind | exrail_command per variant | `intrinsic.rs` |
| Parser | `@intrinsic("name")` annotation parses | `parser/proc.rs` |
| Parser | no annotation = None | `parser/proc.rs` |
| Checker | intrinsic annotation resolved to IntrinsicKind | `checker.rs` |
| Checker | unknown intrinsic name | `checker.rs` |
| MIR | intrinsic call → Op::Intrinsic | `mir.rs` |
| MIR | normal call → Op::Call unchanged | `mir.rs` |
| DCE | side-effecting intrinsic preserved | `dce.rs` |
| DCE | pure intrinsic eliminated when unused | `dce.rs` |
| DCE | pure intrinsic preserved when used | `dce.rs` |
| MirVerify | Intrinsic with Unknown arg → error | `mir.rs` |
| Integration | full pipeline round-trip | tests/ |
| Clippy | no warnings | CI gate |

## Rollback Plan

All changes are additive (new enum variants + new files + new fields). No existing behavior changes. Rollback is `git revert` of the phase commit. If an individual wave breaks tests, fix the specific match arm or parser combinator — no structural undo needed.

## Detailed Step Reference

### Wave 1 — IntrinsicKind enum
```
rail-core/src/intrinsic.rs (NEW, ~120 lines)
rail-core/src/lib.rs       (+1 line: pub mod intrinsic;)
```

### Wave 2 — Lexer + Parser
```
rail-core/src/lexer.rs     (+3 lines: Token::At, Token::Intrinsic)
rail-core/src/ast.rs       (+4 lines: ProcDef.intrinsic field, update ProcDef::new)
rail-core/src/parser/proc.rs (+15 lines: annotation combinator + combinator re-chain)
```

### Wave 3 — Checker
```
rail-core/src/semantic/ir.rs      (+4 lines: ProcData.intrinsic, import)
rail-core/src/semantic/checker.rs  (+5 lines: resolve intrinsic in check_proc)
```

### Wave 4 — Op::Intrinsic
```
rail-core/src/optimizer/types.rs        (+6 lines: Op::Intrinsic variant, result_type)
rail-core/src/optimizer/passes/visit.rs  (+4 lines: walk_operands, walk_operands_mut)
rail-core/src/optimizer/mir.rs           (+20 lines: check_temp_defined, verify match)
```

### Wave 5 — Lowering + DCE
```
rail-core/src/optimizer/mir.rs      (+25 lines: intrinsic_map, lookup in lower_expr)
rail-core/src/optimizer/passes/dce.rs (+10 lines: side-effect match for Op::Intrinsic)
```

### Wave 6 — Tests
```
~30 new test functions across existing test modules. No new test files needed.
```

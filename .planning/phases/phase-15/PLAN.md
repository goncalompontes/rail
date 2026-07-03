# Plan: Stabilize MIR — Spec + Display Impls

**Phase:** 15
**Created:** 2026-07-03
**Status:** planned

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | MIR_SPEC.md scope | Documents all types, invariants, lowering rules, and optimization pipeline. Written first, zero code deps. |
| D-02 | Display format convention | `TempId` → `t0`, `t1`; `BlockId` → `bb0`, `bb1`; Values show type suffix; Ops show mnemonic-style. Consistent with SSA IR conventions. |
| D-03 | LowerErrorKind Display | New impl alongside existing LowerError Display (which delegates to kind). |
| D-04 | Dependency order | Leaves → composite: types with no MIR deps first (TempId, BlockId, ReturnType, LowerErrorKind), then Value/Op/Instruction, then Terminator/BasicBlock, then Cfg/MirProgram. |
| D-05 | Verification gates | 4 gates: build check, test pass, clippy clean, spec review. |

## Overview

Stabilize the MIR layer by writing a comprehensive specification document and
adding `fmt::Display` implementations for all MIR types. The Display impls
enable readable MIR dumps for debugging, testing, and error messages. The spec
captures the design knowledge that is currently implicit in the code.

## Requirements

1. **MIR_SPEC.md** must document all MIR types, formal invariants, HIR→MIR lowering rules, optimization pipeline, and Op semantics
2. **Display impls** must exist for every MIR type, following a consistent format
3. **LowerErrorKind** must get its own Display impl (LowerError already has one)
4. **`cargo test -p rail-core`** must pass after each wave
5. **`cargo clippy -p rail-core -- -D warnings`** must pass after each wave

## Architecture Changes

- New file: `docs/MIR_SPEC.md` — comprehensive MIR specification
- Modified: `rail-core/src/optimizer/types.rs` — add Display impls for TempId, BlockId, Value, Op, Instruction, Terminator, BasicBlock, Cfg, MirProgram, ReturnType, LowerErrorKind
- No new types, no schema changes, no new dependencies

## Waves

### Wave 1 — MIR Specification Document

**Files:** `docs/MIR_SPEC.md` (NEW)
**Trace:** D-01 (spec scope), D-03 (spec covers all invariants)

Write a comprehensive MIR specification. The document covers:

1. **Overview** — what MIR is, its role in the compiler pipeline
2. **Type Reference** — every MIR type with field-by-field semantics:
   - `TempId` — unique temporary value identifier, sequential allocation
   - `BlockId` — slotmap key for basic blocks
   - `Value<'tcx>` — `Const(Literal)` vs `Temp(TempId, Ty)`; value type access
   - `Op<'tcx>` — all 7 variants: Binary, Unary, Call, MethodCall, Field, Copy, MakeComposite
   - `Instruction<'tcx>` — `(dst: TempId, op: Op)` pair
   - `Terminator<'tcx>` — Return, Jump, Branch
   - `BasicBlock<'tcx>` — instructions + terminator
   - `ReturnType<'tcx>` — Declared, Unspecified, Never
   - `Cfg<'tcx>` — entry block, block map, return type
   - `MirProgram<'tcx>` — procedure map, name map, startup CFG
   - `LowerError` / `LowerErrorKind` — error types
   - `OptimizeError` — error types
   - `CallGraph` — inter-procedural analysis structure
3. **Formal Invariants:**
   - Structural: every TempId referred to by a Value::Temp must have been produced by a prior instruction in the same or dominating block; every BlockId in a Terminator must exist in the CFG; the entry_block must be present in blocks
   - Verification: MirVerify checks (all temps referenced are valid temps, MakeComposite arg types match, binary/unary op operands match expected types, branch condition is Bool, call args have known types, return type is not Unknown)
   - Post-conditions after optimization: no dead code, constants folded, no dead branches, no jump chains, MakeComposite of literals folded
4. **HIR→MIR Lowering Rules:**
   - How each `HirExprKind` variant maps to MIR ops and temporaries
   - If-expression lowering (branch with conditional + join block)
   - Block lowering (sequential statements, last expression becomes return)
   - Binding lowering (`let x = expr` → lower expr, store in locals map)
   - Procedure lowering (params → initial temps, body → entry block)
5. **Optimization Pipeline:**
   - Pass ordering and the fixpoint loop
   - Intra-procedural: `fold_constants`, `propagate_constants`, `fold_make_composite`, `dce`, `eliminate_dead_branches`, `collapse_jump_chains`, `inline_const_calls`
   - Inter-procedural: `fold_constants_ip`, `dce_program`
   - What each pass guarantees after execution
   - Fixpoint semantics: loop until no pass reports change (max 100 iterations per-CFG, 10 for program-level)
6. **Op Variant Semantics:**
   - Each variant with its operand types, result type, and constraints
   - Binary ops: arithmetic (Add, Sub) preserve operand type; comparison (Eq, Ne, Lt, Gt, Le, Ge) produce Bool; logical (And, Or) require Bool
   - Copy: identity operation, operand type matches result
   - Call: callee must be a known ProcId, args must match parameter types
   - MethodCall: receiver type determines method dispatch
   - Field: receiver must be a composite type with the named field
   - MakeComposite: arg types must match composite field types in order
   - Unary: currently Not (bool negation) and Neg (numeric negation)

**Verify:** File exists, rendered markdown is correct, `cargo check -p rail-core` still passes (no code changes)

### Wave 2 — Display for Leaf Types (TempId, BlockId, ReturnType, LowerErrorKind)

**Files:** `rail-core/src/optimizer/types.rs`
**Trace:** D-02 (display format), D-04 (leaves first)

Add `fmt::Display` implementations for the four leaf types (types that have no dependency on other MIR Display impls):

1. **`TempId`** — format as `t<N>` where N is the raw `u32` value
   ```
   TempId(0) → "t0"
   TempId(5) → "t5"
   ```

2. **`BlockId`** — format as `bb<N>` where N is the slotmap key index. slotmap keys expose `.data()` → `u64`. Display the lower bits as the block number.
   ```
   BlockId → "bb0", "bb1", etc.
   ```
   Note: `BlockId` is a slotmap `new_key_type!` which generates a newtype. We need to implement Display on it. Slotmap keys implement `Into<u64>` via `.data()` — use that.

3. **`ReturnType`** — format based on variant:
   ```
   ReturnType::Declared(ty) → "-> {ty}"   (using Ty's Debug for now, or just "{ty:?}")
   ReturnType::Unspecified → ""
   ReturnType::Never      → "!"
   ```
   Since `Ty` doesn't have `Display` yet, use `Debug` format or a simple wrapper. For now: `ReturnType::Declared(ty)` → `"-> {ty:?}"`. This is acceptable since Ty display is not in scope for this phase.

4. **`LowerErrorKind`** — new Display impl matching the pattern used by `LowerError`:
   ```
   LowerErrorKind::UnresolvedName(spur) → "unresolved name `{resolved}` in MIR lowering"
   LowerErrorKind::IndirectCall         → "indirect calls are not supported in MIR lowering"
   ```
   Then update `LowerError::Display` to delegate to `self.kind.fmt(f)` (with optional span prefix).

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

### Wave 3 — Display for Value and Op

**Files:** `rail-core/src/optimizer/types.rs`
**Trace:** D-02 (format convention), D-04 (inner types before containers)

Add Display impls for `Value` and `Op`:

1. **`Value<'tcx>`**
   ```
   Value::Const(Literal::Int(42))   → "42"
   Value::Const(Literal::Float(3.14)) → "3.14"
   Value::Const(Literal::Bool(true))   → "true"
   Value::Const(Literal::String(spur)) → "\"{resolved}\""
   Value::Const(Literal::Unit)        → "()"
   Value::Temp(t, ty)                 → "t0: Int"   (temp id then type, using ty Debug)
   ```
   For the Temp case, format as `t<N>: {ty:?}` to always show the type.

2. **`Op<'tcx>`** — each variant with its own format. Show the op kind (as a short mnemonic) followed by operands:
   ```
   Op::Binary { op: Add, lhs: v1, rhs: v2 } → "add v1, v2"
   Op::Binary { op: Sub, lhs: v1, rhs: v2 } → "sub v1, v2"
   Op::Binary { op: Eq, lhs: v1, rhs: v2 }  → "eq v1, v2"
   Op::Binary { op: Ne, ... }               → "ne ..."
   Op::Binary { op: Lt, ... }               → "lt ..."
   Op::Binary { op: Gt, ... }               → "gt ..."
   Op::Binary { op: Le, ... }               → "le ..."
   Op::Binary { op: Ge, ... }               → "ge ..."
   Op::Binary { op: And, ... }              → "and ..."
   Op::Binary { op: Or, ... }               → "or ..."
   Op::Unary { op: Not, operand }           → "not operand"
   Op::Unary { op: Neg, operand }           → "neg operand"
   Op::Call { callee, args }               → "call proc_{callee:?}(args...)"
   Op::MethodCall { receiver, method, args } → "method_call receiver.{method}(args...)"
   Op::Field { receiver, name }            → "field receiver.{name}"
   Op::Copy(val)                            → "copy val"
   Op::MakeComposite { ty, args }           → "make_composite {ty:?}(args...)"
   ```
   For `ProcId` and `Spur` in display, use their Debug format or resolve through the interner. Since resolving Spur requires the interner and we don't want to thread it through Display, use `{:?}` for ProcId (shows the slotmap key) and resolve Spur names via `crate::interner::resolve(*method)`.

   Actually, for MethodCall and Field, we can resolve Spur names. For Call callee, ProcId:? is fine. Let's use:
   - `Spur` values → resolve via `crate::interner::resolve()`
   - `ProcId` → format as `proc_{:?}` or just `{:?}`
   
   Wait, we also reference `crate::interner::resolve` in the existing LowerError Display. So that pattern is already established. Let's use it consistently.

   For Call: `"call #{callee:?}"` — keep it compact since ProcId is a slotmap key
   For MethodCall: `"method_call t{N}.{method_name}(...)"` — resolve method name
   For Field: `"field t{N}.{field_name}"` — resolve field name
   For MakeComposite: `"make_composite {ty:?}"` — no args in display (too verbose)

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

### Wave 4 — Display for Instruction and Terminator

**Files:** `rail-core/src/optimizer/types.rs`
**Trace:** D-02 (format convention), D-04 (inner before outer)

Add Display impls for `Instruction` and `Terminator`:

1. **`Instruction<'tcx>`** — format as assignment:
   ```
   Instruction { dst: TempId(0), op: op } → "t0 = <op display>"
   ```
   Simple: `"{dst} = {op}"`

2. **`Terminator<'tcx>`** — format based on variant:
   ```
   Terminator::Return(None)            → "return"
   Terminator::Return(Some(val))       → "return val"
   Terminator::Jump(block)             → "jump bb<N>"
   Terminator::Branch { cond, then, else_ } → "branch t<N>, bb<N>, bb<N>"
   ```

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

### Wave 5 — Display for BasicBlock, Cfg, and MirProgram

**Files:** `rail-core/src/optimizer/types.rs`
**Trace:** D-02 (format convention), D-04 (composite types last)

Add Display impls for the remaining container types:

1. **`BasicBlock<'tcx>`** — show the block contents indented:
   ```
   {block_id}:
     {instruction_0}
     {instruction_1}
     {terminator}
   ```
   Note: BasicBlock doesn't know its own BlockId. The Display impl will show just the instructions and terminator, indented. The caller (Cfg) will prefix with the block label.

   Format:
   ```
     t0 = add 1, 2
     t1 = call #proc1()
     return t1
   ```

2. **`Cfg<'tcx>`** — show all blocks in order from entry, with labels:
   ```
   bb0:
     t0 = add 1, 2
     return
   bb1:
     t1 = copy t0
     jump bb0
   ```
   Print entry block first, then all other blocks in insertion order.

3. **`MirProgram<'tcx>`** — show all procedures with their names:
   ```
   proc main:
     bb0:
       t0 = add 1, 2
       return
   
   proc helper:
     bb0:
       t0 = call #proc2()
       return
   
   startup:
     bb0:
       ...
   ```
   For each proc: `proc {name}:\n{cfg}`. For startup: `startup:\n{cfg}`.
   Use `crate::interner::resolve()` for proc names from the `proc_names` map.
   If a proc has no name in `proc_names`, fall back to `proc_{id:?}`.

**Verify:** `cargo check -p rail-core && cargo test -p rail-core && cargo clippy -p rail-core -- -D warnings`

### Wave 6 — Verification Pass

**Files:** All modified files + `docs/MIR_SPEC.md`
**Trace:** D-05 (verification gates)

Final verification to ensure everything is clean:

1. `cargo check -p rail-core` — no compilation errors
2. `cargo test -p rail-core` — all tests pass
3. `cargo clippy -p rail-core -- -D warnings` — no warnings
4. Manual review: `docs/MIR_SPEC.md` is accurate and complete
5. Manual review: all Display output renders sensibly for a sample MIR program

**Verify:** All 5 checks pass

## Verification Gates (from D-05)

1. `cargo check -p rail-core` passes for each wave
2. `cargo test -p rail-core` passes for each wave
3. `cargo clippy -p rail-core -- -D warnings` passes for each wave
4. MIR_SPEC.md is present and accurate after Wave 1

## Rollback Plan

All changes are additive (new Display impls + new docs file). No existing behavior changes. Rollback is a simple `git revert` of the phase commit. If Display formatting is wrong, fix the format string — no structural changes needed.

## Detailed Step Reference

### Wave 1 — MIR_SPEC.md

```
docs/MIR_SPEC.md (NEW, ~300-400 lines)
```

Sections:
- `# MIR Specification` — title + intro
- `## 1. Overview` — what MIR is, pipeline position
- `## 2. Type Reference` — every type with field docs
- `## 3. Formal Invariants` — structural, verification, optimization post-conditions
- `## 4. HIR→MIR Lowering` — per HirExprKind mapping
- `## 5. Optimization Pipeline` — pass order, fixpoint, guarantees
- `## 6. Op Semantics` — per-variant operand types and constraints

### Wave 2 — Leaf Type Display Impls

In `rail-core/src/optimizer/types.rs`, add after the existing Display for `LowerError`:

```rust
impl std::fmt::Display for TempId { ... }
impl std::fmt::Display for BlockId { ... }
impl std::fmt::Display for ReturnType<'_> { ... }
impl std::fmt::Display for LowerErrorKind { ... }
```

Then update `LowerError::Display` to delegate to `LowerErrorKind::Display`. Specifically: if `self.span` is `Some(span)`, prefix with `"[{span:?}] "`.

### Wave 3 — Value and Op Display

In `rail-core/src/optimizer/types.rs`:

```rust
impl std::fmt::Display for Value<'_> { ... }
impl std::fmt::Display for Op<'_> { ... }
```

For `Value::Const(Literal::String(spur))`, resolve the interned string.
For `Op::Call`, format callee ProcId with Debug.
For `Op::MethodCall` and `Op::Field`, resolve the Spur method/field name via `crate::interner::resolve()`.

### Wave 4 — Instruction and Terminator Display

```rust
impl std::fmt::Display for Instruction<'_> { ... }
impl std::fmt::Display for Terminator<'_> { ... }
```

Instruction: `"{dst} = {op}"`
Terminator: per-variant format strings as specified above.

### Wave 5 — BasicBlock, Cfg, MirProgram Display

```rust
impl std::fmt::Display for BasicBlock<'_> { ... }
impl std::fmt::Display for Cfg<'_> { ... }
impl std::fmt::Display for MirProgram<'_> { ... }
```

BasicBlock shows indented instructions + terminator.
Cfg formats as labeled blocks.
MirProgram formats as named procedures with their CFGs.

### Wave 6 — Verification

Run all 5 verification gates. Fix any issues found.

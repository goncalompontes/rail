# MIR Specification

**Version:** Phase 15
**Layer:** Mid-level Intermediate Representation
**Role:** Compiler IR between HIR (type-checked AST) and EXRAIL codegen

---

## 1. Overview

MIR (Mid-level Intermediate Representation) is a control-flow-graph-based IR
produced by lowering from HIR. It sits between type checking and codegen in the
compiler pipeline:

```
HIR (type-checked AST) → MIR (lowering) → MIR (optimization) → EXRAIL (codegen)
```

MIR is:
- **CFG-based** — each procedure is a control-flow graph of basic blocks
- **Typed** — every temporary value carries its `Ty` from the type checker
- **SSA-style** — each temporary is defined exactly once (but not strictly SSA:
  if-expressions use the shared-temp approach, not phi nodes)
- **Monomorphized-ready** — calls use direct `ProcId` references,
  composite types carry their `Ty` directly

---

## 2. Type Reference

### 2.1 `TempId`

```rust
pub struct TempId(u32);
```

A unique identifier for a temporary value. Temps are allocated sequentially by
`MirLower::alloc_temp` during lowering. Each `TempId` is used exactly once as
an `Instruction::dst` within a single CFG (SSA-style, per proc).

**Display format:** `t0`, `t1`, `t2`, ... (0-indexed by the internal u32)

### 2.2 `BlockId`

```rust
// slotmap new_key_type! — opaque u64 handle
pub struct BlockId;
```

A unique identifier for a basic block within a CFG. Allocated by `slotmap` when
inserting a `BasicBlock` into `Cfg::blocks`. The numeric value is the slotmap
key index, which is reused on removal (slotmap behavior).

**Display format:** `bb0`, `bb1`, `bb2`, ...

### 2.3 `Value<'tcx>`

```rust
pub enum Value<'tcx> {
    Const(Literal),
    Temp(TempId, Ty<'tcx>),
}
```

A value that an instruction can operate on:

- **`Const(Literal)`** — a compile-time known constant. The literal carries no
  type annotation in MIR — types for constants are inferred from context.
- **`Temp(TempId, Ty<'tcx>)`** — a reference to a temporary defined by a prior
  instruction. The `Ty` is embedded directly per D-06 (no TyIdx indirection).

**Method:** `Value::type_() -> Option<Ty<'tcx>>` returns `None` for `Const` and
`Some(ty)` for `Temp`.

**Display format:**
- `Const(Literal::Int(42))` → `42`
- `Const(Literal::Bool(true))` → `true`
- `Const(Literal::Unit)` → `()`
- `Temp(t0, Int)` → `t0: Int`

### 2.4 `Op<'tcx>`

```rust
pub enum Op<'tcx> {
    Binary { op: BinaryOp, lhs: Value<'tcx>, rhs: Value<'tcx> },
    Unary { op: UnaryOp, operand: Value<'tcx> },
    Call { callee: ProcId, args: Vec<Value<'tcx>> },
    MethodCall { receiver: Value<'tcx>, method: Spur, args: Vec<Value<'tcx>> },
    Field { receiver: Value<'tcx>, name: Spur },
    Copy(Value<'tcx>),
    MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> },
}
```

A MIR operation. Each variant is described in detail in §6. See also
`Op::result_type()` which returns the result type when determinable from MIR
alone.

**Display format (mnemonic style):**
- `Binary { op: Add, lhs, rhs }` → `add lhs, rhs`
- `Unary { op: Not, operand }` → `not operand`
- `Call { callee, args }` → `call #{callee:?}(args...)`
- `MethodCall { method, args, .. }` → `meth method_name(args...)`
- `Field { name, .. }` → `field field_name`
- `Copy(val)` → `copy val`
- `MakeComposite { ty, .. }` → `make_composite {ty:?}`

### 2.5 `Instruction<'tcx>`

```rust
pub struct Instruction<'tcx> {
    pub dst: TempId,
    pub op: Op<'tcx>,
}
```

A single MIR instruction: computes `op` and stores the result in `dst`. The
`dst` temp is available for use by subsequent instructions in the same or
dominated blocks.

**Display format:** `t0 = add t1, t2`

### 2.6 `Terminator<'tcx>`

```rust
pub enum Terminator<'tcx> {
    Return(Option<Value<'tcx>>),
    Jump(BlockId),
    Branch { cond: TempId, then_block: BlockId, else_block: BlockId },
}
```

How a basic block ends:

- **`Return(Some(val))`** — procedure returns `val`. `Return(None)` — returns
  unit (used for procedures with no declared return type, or void).
- **`Jump(target)`** — unconditional transfer to `target` block.
- **`Branch { cond, then, else_ }`** — if `cond` is true, go to `then`;
  otherwise go to `else_`. `cond` must have type `Bool`.

**Display format:**
- `Return(None)` → `return`
- `Return(Some(val))` → `return val`
- `Jump(bbN)` → `jump bbN`
- `Branch { cond, then, else_ }` → `branch tN, bbM, bbK`

### 2.7 `BasicBlock<'tcx>`

```rust
pub struct BasicBlock<'tcx> {
    pub instructions: Vec<Instruction<'tcx>>,
    pub terminator: Terminator<'tcx>,
}
```

A linear sequence of instructions, always terminated by exactly one terminator.
Basic blocks have the following properties:

- **Single entry** — control enters only at the first instruction
- **Single exit** — control leaves only via the terminator
- **No branching** — there is no control flow within the instruction sequence

### 2.8 `ReturnType<'tcx>`

```rust
pub enum ReturnType<'tcx> {
    Declared(Ty<'tcx>),
    Unspecified,
    Never,
}
```

The return type annotation of a procedure:

- **`Declared(ty)`** — the procedure has an explicit `-> Type` annotation
- **`Unspecified`** — no return type annotation (defaults to unit `()`)
- **`Never`** — used for startup blocks that never return normally

### 2.9 `Cfg<'tcx>`

```rust
pub struct Cfg<'tcx> {
    pub entry_block: BlockId,
    pub blocks: SlotMap<BlockId, BasicBlock<'tcx>>,
    pub ret_ty: ReturnType<'tcx>,
}
```

Control-flow graph for a single procedure. The `entry_block` is the starting
point. All blocks reachable from `entry_block` form the procedure's CFG.

### 2.10 `MirProgram<'tcx>`

```rust
pub struct MirProgram<'tcx> {
    pub procs: HashMap<ProcId, Cfg<'tcx>>,
    pub proc_names: HashMap<ProcId, Spur>,
    pub startup: Option<Cfg<'tcx>>,
}
```

The full MIR program:

- **`procs`** — map from typed `ProcId` to CFG for each procedure and binding.
  Binding decls are lowered to single-block CFGs with synthetic ProcIds.
- **`proc_names`** — map from `ProcId` to the procedure name (for display and
  entry-point detection). Bindings appear here with their name.
- **`startup`** — optional CFG for the `startup { }` block.

### 2.11 Error Types

```rust
pub struct LowerError {
    pub kind: LowerErrorKind,
    pub span: Option<SimpleSpan>,
}

pub enum LowerErrorKind {
    UnresolvedName(Spur),
    IndirectCall,
}
```

Errors during HIR→MIR lowering:

- **`UnresolvedName(spur)`** — a name reference could not be resolved to a local
  binding or parameter in the current scope.
- **`IndirectCall`** — a call expression whose callee is not a direct path
  reference (not yet supported — only direct `ProcId` calls are allowed).

Also `OptimizeError` with variant `RecursionLimit(Vec<ProcId>)` for when the
call graph contains cycles that prevent topological ordering.

### 2.12 `CallGraph`

```rust
pub struct CallGraph {
    pub calls: HashMap<ProcId, HashSet<ProcId>>,
    pub called_by: HashMap<ProcId, HashSet<ProcId>>,
}
```

Inter-procedural analysis structure:

- `calls` — maps each proc to the set of procs it calls
- `called_by` — maps each proc to the set of procs that call it
- Built by scanning all `Op::Call` instructions across all blocks
- Supports topological sort (Kahn's algorithm) and reachability analysis (BFS)

---

## 3. Formal Invariants

### 3.1 Structural Invariants

These invariants hold for every well-formed MIR program:

| # | Invariant | Enforcement |
|---|-----------|-------------|
| S1 | Every `Value::Temp(id, _)` must refer to a `TempId` defined as `dst` in some instruction in the **same CFG** | `MirVerify::check_temp_defined` |
| S2 | Every `Terminator::Jump(block)` or `Branch { .., then_block, else_block }` must reference a `BlockId` that exists in `Cfg::blocks` | Implicit — lowering always creates blocks before referencing them |
| S3 | `Cfg::entry_block` must exist in `Cfg::blocks` | Lowering inserts entry_block before any instructions |
| S4 | Each `TempId` is defined exactly once per CFG (single `dst` assignment) | Lowering guarantees via `alloc_temp` which increments a counter |
| S5 | Every basic block has exactly one terminator | Lowering always sets the terminator; `Cfg` construction ensures it's never missing |
| S6 | No self-loops in `Terminator::Jump` or `Branch` | Not explicitly enforced (a self-looping block is valid but indicates a bug) |

### 3.2 Verification Invariants (checked by `MirVerify`)

| # | Invariant | Check | Error Example |
|---|-----------|-------|---------------|
| V1 | Branch condition temp must have type `Bool` | `Branch { cond }` — lookup defining instr's result_type | `"Branch cond t0 type is Int, expected Bool"` |
| V2 | Binary op operands must have matching types | `lhs.type_() == rhs.type_()` | `"Binary Add lhs Int != rhs Bool"` |
| V3 | Binary op operands must satisfy per-op constraints | `verify_binary_op`: And/Or→Bool, Add/Sub→Int/Float, Comparisons→Int/Float/Bool | `"Binary And requires Bool, got Int"` |
| V4 | Unary `Neg` operand must be Int or Float | `operand.type_()` check | `"Unary Neg requires Int or Float, got Bool"` |
| V5 | Unary `Not` operand must be Bool | `operand.type_()` check | `"Unary Not requires Bool, got Int"` |
| V6 | Call args must not have Unknown type | `Value::Temp(_, Unknown)` rejection | `"Call arg 0 has Unknown type"` |
| V7 | MakeComposite args must not have Unknown type | Same pattern as V6 | `"MakeComposite arg 1 has Unknown type"` |
| V8 | Return type must not be Unknown | `self.ret_ty` check against `TyKind::Unknown` | `"Return type is Unknown"` |

**Known gap (V1):** Comparison binary ops (Eq, Ne, Lt, Gt, Le, Ge) produce Bool
as their result, but `Op::result_type()` returns `None` for comparisons because
the verifier doesn't have access to the `Bool` `Ty` value from the type arena.
This means V1 only catches non-Bool types when the defining instruction can
report its result — comparison-fed branches are not rejected. This is tracked
as `TODO(R1)` in the code.

### 3.3 Optimization Post-Conditions

After a full optimization run (`MirProgram::optimize()`), the following are
guaranteed:

| # | Post-condition | Pass | Notes |
|---|---------------|------|-------|
| O1 | All constant-foldable expressions are replaced with `Copy(Const(..))` | `fold_constants` | Integer overflow uses checked arithmetic |
| O2 | All `Value::Temp` references to constant-defining instructions are replaced with the constant value | `propagate_constants` | Enables further folding |
| O3 | `MakeComposite` with all-const args is replaced with `Copy(Const(Unit))` | `fold_make_composite` | Placeholder — composite constant repr deferred to codegen |
| O4 | Dead code (instructions whose `dst` is unused and has no side effects) is removed | `DCE` | Call/MethodCall preserved even if unused |
| O5 | `Branch(true, then, else)` → `Jump(then)`, `Branch(false, then, else)` → `Jump(else)` | `eliminate_dead_branches` | Requires constant condition |
| O6 | Single-predecessor jump chains are collapsed: A→Jump(B)→Jump(C) → A→Jump(C) | `collapse_jump_chains` | Preserves multi-predecessor blocks |
| O7 | Pure constant-returning procs have their calls replaced with the constant value | `inline_const_calls` | Conservative — only entry-block returns |
| O8 | Unreachable procs (not reachable from entry points "main" or "startup") are removed | `dce_program` | Uses BFS from named entry points |
| O9 | Call graph cycles are detected and reported | `topological_sort` | Reported as `OptimizeError::RecursionLimit` |
| O10 | All intra-procedural passes have reached fixpoint | `Cfg::optimize()` loop | Max 100 iterations per CFG, 10 for program-level |

### 3.4 Pipeline Invariants

| # | Invariant | Rationale |
|---|-----------|-----------|
| P1 | `Cfg::optimize()` runs to fixpoint before `MirProgram::optimize()` does inter-procedural passes | Ensures constants are folded intra-procedurally before IP analysis |
| P2 | `fold_constants_ip` processes leaves-first (callees before callers) | Caller folding depends on callee results being available |
| P3 | Call graph is rebuilt each outer iteration | Inlining changes call edges |
| P4 | `eliminate_dead_branches` runs before `collapse_jump_chains` | Eliminating dead branches creates new jump chains to collapse |
| P5 | DCE runs after every folding pass | Folding creates dead code (e.g., folding `t0 = add 1, 2` → `t0 = copy 3` makes the `add` pattern unused) |

---

## 4. HIR→MIR Lowering Rules

### 4.1 Entry Point

`MirLower::lower(&HirProgram) -> Result<MirProgram, LowerError>`

The lowering entry point iterates three sources:

1. **`hir.proc_table`** — each (`ProcId`, `ProcData`) pair becomes a `Cfg` in
   `MirProgram::procs`. Params are registered in the locals map with sequential
   TempIds. The body is lowered into the entry block.
2. **`hir.startup_items`** — each `HirItem::Startup(body)` becomes the
   `MirProgram::startup` CFG with `ReturnType::Never`.
3. **`hir.binding_table`** — each (`BindingId`, `BindingData`) pair is lowered to
   a single-block CFG with a synthetic `ProcId`, stored in the same `procs` map.

### 4.2 Expression Lowering

| HirExprKind | MIR Output | Notes |
|-------------|------------|-------|
| `Lit(literal)` | Returns `Value::Const(literal)` | No instruction emitted |
| `Path(_, name)` | Emits `Copy(Value::Temp(src, ty))` to new dst | Looks up name in `locals` map; errors with `UnresolvedName` if missing |
| `Binary { op, lhs, rhs }` | Lower lhs → v1, rhs → v2, emit `Op::Binary { op, v1, v2 }` | Type-checked in HIR, types preserved |
| `Unary { op, operand }` | Lower operand → v, emit `Op::Unary { op, v }` | |
| `If { cond, then, else_ }` | Diamond CFG (see §4.4) | Shared-temp approach, no phi |
| `Block(block)` | Lower block statements, return last value or `Const(Unit)` | |
| `Call { callee, args }` | Lower callee → verify direct ProcId, lower args → emit `Op::Call { callee, args }` | Indirect calls rejected with `IndirectCall` error |
| `MethodCall { callee, method, args }` | Lower callee/receiver + args → emit `Op::MethodCall` | Method dispatch deferred to codegen |
| `Field { receiver, name }` | Lower receiver → emit `Op::Field` | Field offset resolved during codegen |
| `Paren(inner)` | Transparent — delegates to inner expression | Zero-cost |
| `MakeComposite { ty, args }` | Lower all args → emit `Op::MakeComposite { ty, args }` | Args in positional order matching field types |

### 4.3 Statement Lowering

Block lowering processes statements sequentially:

```
HirStmt::Expr(expr) → lower_expr, keep last_val
HirStmt::Block(block) → lower_block recursively, keep last_val
HirStmt::Binding { name, value } → lower value, emit Copy to new dst, insert name→dst in locals map
```

The return value of a block is `last_val` (the result of the last expression,
or `None` if the block was empty).

### 4.4 If-Expression Lowering (Diamond CFG)

If-expressions produce a 4-block diamond:

```
entry_block:
  ... cond instructions ...
  branch cond_temp, then_block, else_block

then_block:
  ... then_expr instructions ...
  result_temp = copy then_val
  jump join_block

else_block:
  ... else_expr instructions ...
  result_temp = copy else_val
  jump join_block

join_block:
  (result_temp holds the final value, available for subsequent code)
```

This uses the **shared-temp** approach (design decision D-08): both branches
write to the same pre-allocated `result_temp`. This is not SSA-canonical but
avoids phi nodes and simplifies codegen. The `result_temp` is allocated before
the branches and is visible to all blocks.

### 4.5 Binding Lowering

Top-level bindings (`let x = expr` or `x = new Type(args)`) become single-block
CFGs:

```
entry_block:
  t0 = lower(expr)    // or lower(MakeComposite)
  result_temp = copy t0
  return result_temp
```

The binding's name is stored in `proc_names` with the synthetic `ProcId` for
reference resolution and entry-point detection.

---

## 5. Optimization Pipeline

### 5.1 Intra-Procedural Fixpoint (`Cfg::optimize`)

```
loop:
  changed |= fold_constants()
  changed |= propagate_constants()
  changed |= fold_make_composite()
  changed |= dce()
  if not changed: break
  if iterations > 100: break
```

Runs to fixpoint with a maximum of 100 iterations. The loop order ensures that
constant folding feeds propagation, which enables more folding, before dead code
is eliminated.

### 5.2 Inter-Procedural Pipeline (`MirProgram::optimize`)

```
Phase 1: Run Cfg::optimize() on all procs + startup
loop (max 10 iterations):
  Phase 2: Build CallGraph
  Phase 3: Topological sort → fold_constants_ip (leaf-first)
  Phase 4: inline_const_calls on all procs + startup
  Phase 5: eliminate_dead_branches on all procs + startup
  Phase 6: collapse_jump_chains on all procs + startup
  Phase 7: Re-run intra-procedural passes
  Phase 8: dce_program (remove unreachable procs)
  if not changed: break
```

Returns `Vec<OptimizeError>` — non-fatal (warnings). Currently only
`RecursionLimit(Vec<ProcId>)` when the call graph has cycles.

### 5.3 Pass Descriptions

#### `fold_constants()`
Scans all instructions. For each `Op::Binary` or `Op::Unary` where ALL operands
are `Value::Const`, computes the result at compile time and replaces the op with
`Op::Copy(Value::Const(result))`.

Handles: Int Add/Sub with checked overflow, all Int comparisons, Bool
Eq/Ne/And/Or, Float Add/Sub (IEEE 754 — no overflow check), Unary Neg (Int with
checked_neg, Float), Unary Not (Bool).

#### `propagate_constants()`
Collects all `Copy(Value::Const(..))` instructions and replaces `Value::Temp(id)`
references with the constant value wherever the temp is used.

#### `fold_make_composite()`
If ALL args of `MakeComposite` are `Value::Const`, replaces with
`Copy(Const(Unit))`. This is a placeholder — the actual composite constant
representation is deferred to codegen (C-01).

#### `dce()` (intra-procedural)
Collects all used temps: operand references, branch conditions, return values.
Removes instructions where the `dst` is unused AND the op has no side effects.
Side-effecting ops (Call, MethodCall) are always preserved.

#### `eliminate_dead_branches()`
Replaces `Branch(true, then, else)` → `Jump(then)` and `Branch(false, then, el)`
→ `Jump(el)` when the condition temp is defined by `Copy(Const(Bool(val)))`.

#### `collapse_jump_chains()`
If block A ends with `Jump(B)` and B has exactly one predecessor (only A),
merge B's instructions into A and adopt B's terminator. Handles A→B→C chains.

#### `fold_constants_ip()` (inter-procedural)
Processes procs in topological order (callees before callers). A proc is
"constant-returning" if its entry block terminates with
`Return(Some(Value::Const(..)))`. Returns a map of `ProcId → Option<Literal>`.

#### `inline_const_calls()`
Replaces `Op::Call { callee }` with `Op::Copy(Value::Const(result))` when the
callee has a known constant result (from `fold_constants_ip`).

#### `dce_program()` (program-level)
Computes reachability from entry points: procs named "main" or "startup", and
any proc called from the startup block. Removes all unreachable procs.

### 5.4 Pass Ordering Rationale

```
fold → propagate → fold_make → DCE
  (intra-procedural fixpoint, enabling chain)

eliminate_dead_branches → collapse_jump_chains
  (branch elimination creates jump chains; collapsing them simplifies the CFG
   before subsequent passes)
```

---

## 6. Op Variant Semantics

### 6.1 `Binary`

```
Binary { op: BinaryOp, lhs: Value<'tcx>, rhs: Value<'tcx> }
```

| `BinaryOp` variant | Operand types | Result type | Semantics |
|--------------------|---------------|-------------|-----------|
| `Add` | Int, Float | Same as operands | `dst = lhs + rhs` |
| `Sub` | Int, Float | Same as operands | `dst = lhs - rhs` |
| `Eq` | Int, Float, Bool | Bool | `dst = lhs == rhs` |
| `Ne` | Int, Float, Bool | Bool | `dst = lhs != rhs` |
| `Lt` | Int, Float | Bool | `dst = lhs < rhs` |
| `Gt` | Int, Float | Bool | `dst = lhs > rhs` |
| `Le` | Int, Float | Bool | `dst = lhs <= rhs` |
| `Ge` | Int, Float | Bool | `dst = lhs >= rhs` |
| `And` | Bool | Bool | `dst = lhs && rhs` (short-circuit deferred to codegen) |
| `Or` | Bool | Bool | `dst = lhs \|\| rhs` (short-circuit deferred to codegen) |

Both operands must have the same type (enforced by V2). The result type for
arithmetic ops matches the operand type (V3). The result type for comparison
ops is Bool, but `Op::result_type()` returns `None` for comparisons (known gap —
see V1 note).

### 6.2 `Unary`

```
Unary { op: UnaryOp, operand: Value<'tcx> }
```

| `UnaryOp` variant | Operand type | Result type | Semantics |
|-------------------|--------------|-------------|-----------|
| `Neg` | Int, Float | Same as operand | `dst = -operand` |
| `Not` | Bool | Bool | `dst = !operand` |

### 6.3 `Call`

```
Call { callee: ProcId, args: Vec<Value<'tcx>> }
```

Direct procedure call. The `callee` must be a known `ProcId` from the type
checker. The call is direct only — indirect calls (where the callee is a
computed expression) are rejected during lowering with `LowerErrorKind::IndirectCall`.

After optimization, all calls to constant-returning procs are inlined
(see O7). Calls remaining after optimization go through to EXRAIL as
`ON*` event handlers or `SEQUENCE` invocations.

### 6.4 `MethodCall`

```
MethodCall { receiver: Value<'tcx>, method: Spur, args: Vec<Value<'tcx>> }
```

Method call on a receiver value. The `method` is an interned string (`Spur`)
identifying the method name. Method dispatch is deferred to codegen, which maps
method names to EXRAIL commands (e.g., `sig.red()` → `RED(pin)`, `delay(500)` →
`DELAY(500)`).

Receiver is lowered as a `Value` (typically the result of a binding lookup).

### 6.5 `Field`

```
Field { receiver: Value<'tcx>, name: Spur }
```

Field access on a composite value. The `name` is an interned field name (`Spur`).
Field access is expected to be resolved to constant offsets during codegen.

### 6.6 `Copy`

```
Copy(Value<'tcx>)
```

Identity operation: copies a value from one place to another. Used for:

- Binding lookups (`let x = expr; x` → `Copy` the result temp)
- Path expressions (`foo` where `foo` is a binding — copy from locals map)
- SSA-style value propagation (ensuring each use gets its own `TempId`)

### 6.7 `MakeComposite`

```
MakeComposite { ty: Ty<'tcx>, args: Vec<Value<'tcx>> }
```

Constructs a composite value. The `ty` identifies the composite type. Arguments
are positional, in field declaration order. The type checker ensures arg types
match field types.

After optimization, if all args are constants, the op is folded to a
placeholder (see O3). Full composite-to-EXRAIL lowering happens during codegen.

---

## 7. Error Handling

MIR lowering errors:

- **`LowerErrorKind::UnresolvedName(spur)`** — A name used in the HIR program
  does not correspond to any local binding or parameter known to the `MirLower`.
  This indicates a bug in HIR construction (name resolution should have caught
  this), not a user-facing error.
- **`LowerErrorKind::IndirectCall`** — A call expression whose callee is not a
  direct `Path(ProcId, _)` reference. Rail's MIR does not support computed/trait
  dispatch calls — all calls must be direct.

Optimization errors are non-fatal warnings:

- **`OptimizeError::RecursionLimit(cycle_procs)`** — The call graph contains a
  cycle, preventing topological sort. The cycle-forming procs are reported.

---

## 8. Pipeline Integration

MIR is currently **NOT connected** to `Session::compile()` on the `main` branch.
The compilation pipeline stops at `HirProgram` output in `session.rs`. MIR
lowering and optimization are test-only features, accessible via:

- `MirLower::new().lower(&hir)` — lower a `HirProgram` to `MirProgram`
- `MirProgram::optimize()` — run all optimization passes
- `MirVerify::new().verify(&cfg)` — validate a CFG's well-formedness

Integration into the main pipeline is planned for when codegen is connected.

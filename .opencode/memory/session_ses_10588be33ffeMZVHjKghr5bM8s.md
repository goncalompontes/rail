<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Fix the MIR lowerer in `rail-core/src/optimizer/mir.rs` at `/home/pontes/rail` to use direct terminator construction instead of the old Unreachable placeholder pattern.

## Context

Steps 1-2 completed:
- TyKind::Never added, Unit Display → "Unit" (type_check.rs)
- Terminator::Unreachable removed (mir.rs)
- All block creation sites now use Terminator::Return as a stopgap

## What needs to change

### 1. lower_if must return (Value<'tcx>, BlockId)

Change signature from:
```rust
fn lower_if(&mut self, cond: &HirExpr<'tcx>, then_expr: &HirExpr<'tcx>, ...) -> Value<'tcx>
```
To:
```rust
fn lower_if(&mut self, cond: &HirExpr<'tcx>, then_expr: &HirExpr<'tcx>, ..., current_block: &mut BlockId) -> Value<'tcx>
```

Where `current_block` is updated to the join block after lowering the if-expression. This way the caller continues from the join block after the diamond.

### 2. lower_if internal changes

Current pattern:
- Creates then/else/join blocks with `Terminator::Unreachable`
- Sets then terminator → `Jump(join_block)`, else → `Jump(join_block)`
- Returns `Value::Temp(result_temp, ty)`
- Leaves join_block with `Unreachable` (the pre-existing bug)

New pattern:
- Creates then/else blocks with `Terminator::Jump(join_block)` directly
- Creates join block with `Terminator::Return` (or whatever the containing block needs — the caller will fix this up)
- Sets current_block to the join block
- Returns `Value::Temp(result_temp, ty)`

```rust
fn lower_if(
    &mut self,
    cond: &HirExpr<'tcx>,
    then_expr: &HirExpr<'tcx>,
    else_expr: Option<&HirExpr<'tcx>>,
    result_ty: Ty<'tcx>,
    cfg: &mut Cfg<'tcx>,
    current_block: &mut BlockId,
) -> Value<'tcx> {
    // Lower condition
    let cond_val = self.lower_expr(cond, cfg, *current_block);
    let cond_temp = self.ensure_temp(cond_val, cond.ty, cfg, *current_block);

    // Pre-allocate result temp
    let result_temp = self.alloc_temp();

    // Create then block with Jump(join) terminator already set
    let join_block = cfg.blocks.insert(BasicBlock {
        instructions: vec![],
        terminator: Terminator::Return, // placeholder — caller adjusts
    });
    let then_block = cfg.blocks.insert(BasicBlock {
        instructions: vec![],
        terminator: Terminator::Jump(join_block),
    });
    let else_block = cfg.blocks.insert(BasicBlock {
        instructions: vec![],
        terminator: Terminator::Jump(join_block),
    });

    // Set current block's terminator to Branch
    cfg.blocks[*current_block].terminator = Terminator::Branch {
        cond: cond_temp,
        then_block,
        else_block,
    };

    // Lower then branch
    let then_val = self.lower_expr(then_expr, cfg, then_block);
    cfg.blocks[then_block].instructions.push(Instruction {
        dst: result_temp,
        op: Op::Copy(then_val),
    });

    // Lower else branch
    let else_val = if let Some(else_expr) = else_expr {
        self.lower_expr(else_expr, cfg, else_block)
    } else {
        Value::Const(Literal::Bool(false))
    };
    cfg.blocks[else_block].instructions.push(Instruction {
        dst: result_temp,
        op: Op::Copy(else_val),
    });

    // Set current_block to join_block so subsequent code continues there
    *current_block = join_block;

    Value::Temp(result_temp, ty)
}
```

### 3. Add ensure_temp helper

```rust
fn ensure_temp(&mut self, val: Value<'tcx>, ty: Ty<'tcx>, cfg: &mut Cfg<'tcx>, block: BlockId) -> TempId {
    match val {
        Value::Temp(t, _) => t,
        Value::Const(c) => {
            let t = self.alloc_temp();
            cfg.blocks[block].instructions.push(Instruction {
                dst: t,
                op: Op::Copy(Value::Const(c)),
            });
            t
        }
    }
}
```

### 4. Update lower_expr for lower_if

In `lower_expr`, the `HirExprKind::If` match arm currently calls:
```rust
HirExprKind::If { cond, then, else_ } => {
    self.lower_if(cond, then, else_.as_deref(), expr.ty, cfg, current_block)
}
```

Change to pass `&mut current_block`:
```rust
HirExprKind::If { cond, then, else_ } => {
    self.lower_if(cond, then, else_.as_deref(), expr.ty, cfg, &mut current_block)
}
```

But wait — `lower_expr` currently takes `current_block: BlockId` by value. Change it to `&mut BlockId` so `lower_if` can update it. Let me rethink...

Actually, the cleanest approach: keep `lower_expr` taking `current_block: BlockId` by value (it doesn't need to change the block). Only `lower_if` needs to modify the current block. Make `lower_if` take `&mut BlockId` and return `Value<'tcx>`. Update the call site in `lower_expr` to pass `&mut current_block`.

### 5. Update lower_block

Change `lower_block` signature to take `&mut BlockId`:
```rust
fn lower_block(&mut self, block: &HirBlock<'tcx>, cfg: &mut Cfg<'tcx>, current_block: &mut BlockId) -> Option<Value<'tcx>> {
```

Inside `lower_block`, when calling `lower_expr` or `lower_if`, pass `*current_block` or `current_block` as appropriate.

For `lower_expr` calls inside `lower_block`:
```rust
HirStmt::Expr(expr) => {
    last_val = Some(self.lower_expr(expr, cfg, *current_block));
}
```
Wait, but if `lower_expr` calls `lower_if` which needs `&mut BlockId`, we have a problem. Let me think again.

OK, the simplest approach: `lower_expr` also takes `&mut BlockId`. This way `lower_if` can freely update it.

```rust
fn lower_expr(&mut self, expr: &HirExpr<'tcx>, cfg: &mut Cfg<'tcx>, current_block: &mut BlockId) -> Value<'tcx> {
```

All internal calls to lower_expr pass `current_block` (already `&mut`):
```rust
HirExprKind::Binary { op, lhs, rhs } => {
    let lhs_val = self.lower_expr(lhs, cfg, current_block);
    let rhs_val = self.lower_expr(rhs, cfg, current_block);
    ...
}
```

And lower_if gets `current_block: &mut BlockId`:
```rust
HirExprKind::If { cond, then, else_ } => {
    self.lower_if(cond, then, else_.as_deref(), expr.ty, cfg, current_block)
}
```

### 6. Update all call sites

- `lower_item` calls `self.lower_block(body, &mut cfg, entry_block)` — change to `&mut entry_block`
- `lower_item` for Binding calls `self.lower_expr(value, &mut cfg, &mut entry_block)` — already passes ref
- `lower_block` calls `self.lower_expr(expr, cfg, current_block)` — already passes ref
- `lower_block` calls `self.lower_block(nested, cfg, current_block)` — already passes ref

Wait, `lower_item` currently calls:
```rust
self.lower_block(body, &mut cfg, entry_block);
```
Since `lower_block` now takes `&mut BlockId`, change to:
```rust
let mut current = entry_block;
self.lower_block(body, &mut cfg, &mut current);
```

Or better: since `entry_block` is a simple copy type (BlockId is a slotmap key, which is Copy), just use:
```rust
let mut entry_block = ...; // creation
self.lower_block(body, &mut cfg, &mut entry_block);
```

Then after lowering the block body, the entry_block variable might have been updated to the join_block if there was an if-expression. Set the entry's terminator:
```rust
// Set final terminator — entry_block may have been updated to join_block
cfg.blocks[entry_block].terminator = Terminator::Return;
```

Actually wait, this doesn't work because `entry_block` was shadowed. Let me be precise:

```rust
let mut current_block = entry_block; // start at entry
self.lower_block(body, &mut cfg, &mut current_block);
// After lowering, current_block might be the join block of an if-expression
// Set Return on whichever block is now current
cfg.blocks[current_block].terminator = Terminator::Return;
```

### 7. Remove the if-let check-and-overwrite patterns

The old code had:
```rust
if matches!(cfg.blocks[entry_block].terminator, Terminator::Unreachable) {
    cfg.blocks[entry_block].terminator = Terminator::Return;
}
```

This was already partially removed in Step 2. Now ensure none remain. The terminator should be set directly:
- For ProcDef/Startup: `cfg.blocks[current_block].terminator = Terminator::Return;` after lowering the body
- For Binding: same pattern
- For if-expressions: already set by lower_if

## Verify

```bash
cargo build -p rail-core 2>&1 && cargo test -p rail-core 2>&1
```

All tests must pass. Return the output.

---

ASSISTANT:
I'll start by reading the current file to understand what needs changing, then make the edits systematically.

Let me first identify all the changes needed:

1. Add `ensure_temp` helper
2. Change `lower_expr` to take `&mut BlockId`
3. Change `lower_block` to take `&mut BlockId`
4. Rewrite `lower_if` to use direct terminator construction + current_block update
5. Update `lower_item` call sites with proper mutable tracking

Let me load the Rust patterns skill for conventions:

---

ASSISTANT:
Good, I have the full picture. Now I'll make all the changes systematically. Let me do multiple edits in parallel where possible.

First, let me add `ensure_temp` and change the function signatures:

---

ASSISTANT:
Plan is confirmed. Let me proceed with the edits.

---

ASSISTANT:
Good. Now change `lower_block` signature to `&mut BlockId`:

---

ASSISTANT:
Now change `lower_expr` signature to `&mut BlockId`:

---

ASSISTANT:
Now rewrite `lower_if` with direct terminator construction and `&mut BlockId`:

---

ASSISTANT:
Now update `lower_item` — the three arms (ProcDef, Startup, Binding):

---

ASSISTANT:
All edits applied. Let me verify the build and tests pass:

---

ASSISTANT:
Build passes. Now run the tests:

---

ASSISTANT:
All 160 tests pass (7 pre-existing ignores, same as before). Let me verify the final file state:

---

ASSISTANT:
Let me verify the key parts with targeted searches:

---

ASSISTANT:
All changes are implemented correctly. Here's a summary:

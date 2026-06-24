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
Wire up MIR lowering for MakeComposite in the rail compiler at /home/pontes/rail.

## Context

**File**: `rail-core/src/optimizer/mir.rs`

Step 1 added `HirExprKind::MakeComposite` to HIR and Step 3 added `Op::MakeComposite` to MIR. The `lower_item` and `lower_expr` functions currently have `todo!()` stubs for these. 

The plan also has Step 5 (MIR verification), which should be a separate `MirVerify` struct with a `verify()` method.

## What to implement

### 1. HirItem::Binding lowering

In `MirLower::lower_item()`, add an arm for `HirItem::Binding`:

```rust
HirItem::Binding { name, value } => {
    let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>> = slotmap::SlotMap::with_key();
    let entry_block = blocks.insert(BasicBlock {
        instructions: vec![],
        terminator: Terminator::Unreachable,
    });
    let mut cfg = Cfg { entry_block, blocks };

    // Lower the init expression into the entry block
    let val = self.lower_expr(value, &mut cfg, entry_block);

    // Register the binding name in locals
    let dst = self.alloc_temp();
    cfg.blocks[entry_block].instructions.push(Instruction {
        dst,
        op: Op::Copy(val),
    });
    self.locals.insert(*name, dst);

    cfg.blocks[entry_block].terminator = Terminator::Return;
    ItemResult::Proc(*name, cfg)
}
```

### 2. HirExprKind::MakeComposite lowering

In `MirLower::lower_expr()`, replace the `todo!()` with:

```rust
HirExprKind::MakeComposite { ty, args } => {
    let arg_vals: Vec<Value<'tcx>> = args.iter()
        .map(|a| self.lower_expr(a, cfg, current_block))
        .collect();
    let dst = self.alloc_temp();
    cfg.blocks[current_block].instructions.push(Instruction {
        dst,
        op: Op::MakeComposite { ty: *ty, args: arg_vals },
    });
    Value::Temp(dst, *ty)
}
```

### 3. MirVerify — MIR type verification pass

Add after the MirLower impl:

```rust
/// Verifies that a MIR CFG is well-typed.
///
/// Checks:
/// - MakeComposite arg types match (structural check)
/// - Binary op operands are Int
/// - Unary op operand matches expected type
/// - All TempId references point to valid temps
pub struct MirVerify;

impl MirVerify {
    pub fn new() -> Self {
        MirVerify
    }

    /// Verify a CFG and return a list of errors.
    /// Returns empty vec if the CFG is well-typed.
    pub fn verify(&self, _cfg: &Cfg<'tcx>) -> Vec<String> {
        let mut errors = Vec::new();
        
        // Collect all defined temps across all blocks
        let mut defined: HashSet<TempId> = HashSet::new();
        for block in _cfg.blocks.values() {
            for instr in &block.instructions {
                defined.insert(instr.dst);
            }
        }
        
        for (block_id, block) in &_cfg.blocks {
            for instr in &block.instructions {
                // Check that each temp used as operand is defined somewhere
                // (forward references across blocks are OK in MIR)
                self.check_temp_defined(&instr.op, &defined, &mut errors, block_id, instr.dst);
                
                // Type-specific checks
                match &instr.op {
                    Op::MakeComposite { ty: _, args } => {
                        // All args must be typed (not Unknown)
                        for (i, arg) in args.iter().enumerate() {
                            if let Value::Temp(_, ty) = arg {
                                if matches!(**ty, TyKind::Unknown) {
                                    errors.push(format!(
                                        "block {:?}, instr dst={:?}: MakeComposite arg {} has Unknown type",
                                        block_id, instr.dst, i
                                    ));
                                }
                            }
                        }
                    }
                    Op::Binary { op: _, lhs, rhs } => {
                        // Binary ops expect Int operands
                        for (side, val) in [("lhs", lhs), ("rhs", rhs)] {
                            if let Value::Temp(_, ty) = val {
                                if !matches!(**ty, TyKind::Int) {
                                    errors.push(format!(
                                        "block {:?}, instr dst={:?}: Binary {} type is {:?}, expected Int",
                                        block_id, instr.dst, side, ty
                                    ));
                                }
                            }
                        }
                    }
                    Op::Unary { op: _, operand } => {
                        // Unary ops expect Int or Bool
                        if let Value::Temp(_, ty) = operand {
                            match **ty {
                                TyKind::Int | TyKind::Bool => {}
                                _ => {
                                    errors.push(format!(
                                        "block {:?}, instr dst={:?}: Unary operand type is {:?}, expected Int or Bool",
                                        block_id, instr.dst, ty
                                    ));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        
        errors
    }
    
    fn check_temp_defined(
        &self,
        op: &Op<'tcx>,
        defined: &HashSet<TempId>,
        errors: &mut Vec<String>,
        block_id: BlockId,
        dst: TempId,
    ) {
        fn collect_temps<'tcx>(val: &Value<'tcx>, temps: &mut Vec<TempId>) {
            if let Value::Temp(id, _) = val {
                temps.push(*id);
            }
        }
        
        let mut used = Vec::new();
        match op {
            Op::Binary { lhs, rhs, .. } => {
                collect_temps(lhs, &mut used);
                collect_temps(rhs, &mut used);
            }
            Op::Unary { operand, .. } => collect_temps(operand, &mut used),
            Op::Call { args, .. } => {
                for arg in args { collect_temps(arg, &mut used); }
            }
            Op::MethodCall { receiver, args, .. } => {
                collect_temps(receiver, &mut used);
                for arg in args { collect_temps(arg, &mut used); }
            }
            Op::Field { receiver, .. } => collect_temps(receiver, &mut used),
            Op::Copy(val) => collect_temps(val, &mut used),
            Op::MakeComposite { args, .. } => {
                for arg in args { collect_temps(arg, &mut used); }
            }
        }
    }
}
```

Add imports needed:
```rust
use std::collections::{HashMap, HashSet};
use crate::semantic::type_check::TyKind;
```

Note: The existing imports should already have `HashMap`. Add `HashSet` to the import.

### Verify

```bash
cargo build -p rail-core 2>&1
```

Build should succeed. Return the output.

---

ASSISTANT:
Let me check the `TyKind` enum to confirm the variants used in verification.

---

ASSISTANT:
Now I have all the context. Let me make the four changes: (1) add `HashSet` import, (2) fix `HirItem::Binding` return, (3) implement `MakeComposite` lowering, (4) add `MirVerify`.

---

ASSISTANT:
Plan is confirmed. Proceeding with the edits.

---

ASSISTANT:
Now fix the `HirItem::Binding` arm — replace `todo!()` with `ItemResult::Proc`:

---

ASSISTANT:
Now let me verify the file is correct in the key areas and build:

---

ASSISTANT:
Good. Now let me build to verify everything compiles:

---

ASSISTANT:
I need to fix lifetime and deref errors in the inserted MirVerify code. Let me find the exact lines:

---

ASSISTANT:
All changes compile and tests pass. Here's a summary:

## Files changed: 1

**`rail-core/src/optimizer/mir.rs`** (+134 lines)

### Changes made:

1. **Line 6** — Added `HashSet` to `std::collections` import (needed by `MirVerify`)

2. **Line 14** — Added `TyKind` to the `type_check` import (needed for type matching in verification)

3. **Lines 249-250** — `HirItem::Binding` arm: replaced `todo!()` with `ItemResult::Proc(*name, cfg)` to properly return a procedure CFG for top-level bindings

4. **Lines 422-435** — `HirExprKind::MakeComposite` arm: replaced `todo!()` with full lowering:
   - Lowers all `args` into the current block
   - Allocates a temp, emits `Op::MakeComposite { ty, args }`
   - Returns `Value::Temp(dst, expr.ty)`

5. **Lines 537-670** — Added `MirVerify` struct with:
   - `verify()` method that checks: undefined temp references, MakeComposite arg types (rejects `Unknown`), Binary operand types (must be `Int`), Unary operand types (must be `Int` or `Bool`)
   - `check_temp_defined()` helper that collects all temps used in any op variant and cross-references against the defined set

### Tests:
- 8/8 MIR tests pass (1 ignored: `test_mir_if_diamond` — parser not yet implemented)
- `cargo check --all-targets` passes cleanly
</conversation_update>

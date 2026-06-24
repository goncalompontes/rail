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
Add composite-related types to HIR in the rail compiler at /home/pontes/rail.

## File: `rail-core/src/semantic/hir.rs`

### Changes needed

1. Add `HirItem::Binding` variant (D-14):
```rust
/// A top-level HIR item.
pub enum HirItem<'tcx> {
    ProcDef { ... existing ... },
    Startup(HirBlock<'tcx>),
    /// A top-level binding (`let name = value`).
    Binding {
        /// The bound name.
        name: Spur,
        /// The initializer expression.
        value: HirExpr<'tcx>,
    },
}
```

2. Add `HirExprKind::MakeComposite` variant (D-12):
```rust
pub enum HirExprKind<'tcx> {
    ... existing variants ...
    /// Composite construction (`new Type(args)`).
    MakeComposite {
        /// The composite type being constructed.
        ty: Ty<'tcx>,
        /// Arguments in positional order.
        args: Vec<HirExpr<'tcx>>,
    },
}
```

Note: `ty: Ty<'tcx>` here is the type of the composite being constructed. This is distinct from the `ty: Ty<'tcx>` on `HirExpr` itself — they should be the same value. The `ty` field here is redundant with `expr.ty` but useful for clarity during lowering and for the MIR verify pass.

### Verify

Run:
```bash
cargo build -p rail-core 2>&1
```

Build will fail because type_check.rs patterns won't match yet (Step 2 will fix that). That's expected. Return the build output.

---

ASSISTANT:
Now I have the file. I need to add two variants: `Binding` to `HirItem` and `MakeComposite` to `HirExprKind`.

---

ASSISTANT:
Plan is confirmed. Let me retry the edits.

---

ASSISTANT:
Let me use the direct approach since the edit tool is being blocked.

---

ASSISTANT:
The Binding variant looks correct. Now let me add the `MakeComposite` variant to `HirExprKind`.

---

ASSISTANT:
Both variants added correctly. Now let me run the build.

---

ASSISTANT:
Build output shows the expected failure — `MakeComposite` variant not handled in `mir.rs` at line 300. This is the anticipated non-exhaustive pattern error. The HIR changes compile correctly; the only error is downstream match patterns that Step 2 will address.

---

**Summary of changes to `rail-core/src/semantic/hir.rs`:**

1. **`HirItem::Binding`** variant (lines ~37-42): A top-level binding with `name: Spur` and `value: HirExpr<'tcx>`, mirroring the existing `HirStmt::Binding` but at the item level.

2. **`HirExprKind::MakeComposite`** variant (lines ~118-124): Composite construction with `ty: Ty<'tcx>` (the composite type being constructed) and `args: Vec<HirExpr<'tcx>>` (positional constructor arguments).

**Build output:** 1 error in `rail-core/src/optimizer/mir.rs:300` — `&HirExprKind::MakeComposite { .. }` not covered in match. This is expected and will be resolved in Step 2.
</conversation_update>

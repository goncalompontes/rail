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
Update HIR to use DefKind paths and type checker to produce ProcTable/BindingTable in the rail compiler at /home/pontes/rail.

## Step 1: Update hir.rs — DefKind paths + restructure HirProgram

In `rail-core/src/semantic/hir.rs`:

### 1a. Add DefKind import and update Path variant

```rust
use crate::semantic::ir::DefKind;
```

Change:
```rust
pub enum HirExprKind<'tcx> {
    Lit(Literal),
    Path(Spur),              // OLD
    ...
```

To:
```rust
pub enum HirExprKind<'tcx> {
    Lit(Literal),
    Path(DefKind),           // NEW — typed
    ...
```

### 1b. Remove HirItem::ProcDef and HirItem::Binding, add Startup-only

Change `HirItem` to only have `Startup`:
```rust
/// A top-level HIR item.
pub enum HirItem<'tcx> {
    /// A startup block (`startup { ... }`).
    Startup(HirBlock<'tcx>),
}
```

### 1c. Update HirProgram to use tables

Add imports:
```rust
use crate::semantic::ir::{ProcTable, BindingTable};
```

Change:
```rust
pub struct HirProgram<'tcx> {
    pub items: Vec<HirItem<'tcx>>,
}
```

To:
```rust
pub struct HirProgram<'tcx> {
    /// Procedure definitions (keyed by ProcId).
    pub proc_table: ProcTable<'tcx>,
    /// Binding/let definitions (keyed by BindingId).
    pub binding_table: BindingTable<'tcx>,
    /// Startup blocks.
    pub startup_items: Vec<HirItem<'tcx>>,
}
```

### 1d. Fix the doc comment for HirExprKind::Path

Update the Path variant doc from:
```rust
/// A name reference: the interned name it resolves to.
Path(Spur),
```
To:
```rust
/// A name reference: the definition it resolves to (typed).
Path(DefKind),
```

## Step 2: Update type_check.rs — produce tables + DefKind paths

### 2a. Add imports

```rust
use crate::semantic::ir::{DefKind, ProcId, BindingId, ProcData, BindingData, ProcTable, BindingTable};
```

### 2b. Update TypeChecker struct

Remove `hir_items: Vec<HirItem<'tcx>>`. Add tables:
```rust
pub struct TypeChecker<'bump, 'tcx> {
    resolutions: &'bump HashMap<NodeId, ResolvedDef>,
    modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
    errors: Vec<TypeError<'tcx>>,
    interner: TypeInterner<'tcx>,
    int_ty: Ty<'tcx>,
    float_ty: Ty<'tcx>,
    bool_ty: Ty<'tcx>,
    string_ty: Ty<'tcx>,
    unit_ty: Ty<'tcx>,
    unknown_ty: Ty<'tcx>,
    hir_exprs: Vec<HirExpr>,         // KEEP for now
    hir_items: Vec<HirItem<'tcx>>,   // REMOVE
    type_table: Vec<Ty<'tcx>>,        // Keep
    proc_table: ProcTable<'tcx>,      // NEW
    binding_table: BindingTable<'tcx>, // NEW
    startup_items: Vec<HirItem<'tcx>>, // NEW — only Startup variants
    typed_defs: &'bump HashMap<NodeId, DefKind>,  // NEW — from resolver
}
```

### 2c. Update TypeChecker::new

Accept typed_defs parameter and initialize new fields:
```rust
pub fn new(
    resolutions: &'bump HashMap<NodeId, ResolvedDef>,
    modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
    ty_arena: &'tcx Bump,
    typed_defs: &'bump HashMap<NodeId, DefKind>,  // NEW
) -> Self {
    // ...
}
```

### 2d. Update check_program

Change return type to return tables instead of HirProgram directly:
```rust
pub fn check_program(
    mut self,
    program: &'bump Program<'bump>,
) -> (Vec<TypeError<'tcx>>, HirProgram<'tcx>) {
    // ...
    (
        self.errors,
        HirProgram {
            proc_table: self.proc_table,
            binding_table: self.binding_table,
            startup_items: self.startup_items,
        },
    )
}
```

### 2e. Update check_proc

Insert into `proc_table` instead of pushing to `hir_items`:
```rust
// In check_proc, instead of:
self.hir_items.push(HirItem::ProcDef { ... });

// Do:
let proc_id = self.proc_table.insert(proc.name.name, ProcData {
    name: proc.name.name,
    params: params,
    ret_ty: ret_ty,
    body: body,
});
```

### 2f. Update check_items for binding handling

For `BindingKind::Const(expr)`:
```rust
BindingKind::Const(expr) => {
    let val_hir = self.infer_expr(expr, decl_types);
    let ty = val_hir.ty;
    decl_types.insert(binding.id, ty);
    // Insert into binding_table
    self.binding_table.insert(binding.name.name, BindingData {
        name: binding.name.name,
        value: val_hir,
        ty,
    });
}
```

### 2g. Update infer_path to return DefKind

The `infer_path` method currently returns `Ty<'tcx>`. It also needs to return the `DefKind` for the path. Change the signature:

```rust
fn infer_path(
    &mut self,
    path: &PathIdent<'bump>,
    decl_types: &HashMap<NodeId, Ty<'tcx>>,
) -> (Ty<'tcx>, Option<DefKind>) {
```

Look up `typed_defs` to find the DefKind for each path:
```rust
let def_kind = self.typed_defs.get(&path.segments[0].id).copied();
```

### 2h. Update infer_expr Path handling

In the `ExprKind::Path(path)` arm:
```rust
ExprKind::Path(path) => {
    let (ty, def_kind) = self.infer_path(path, decl_types);
    let name = path.segments[0].name;
    HirExpr {
        kind: HirExprKind::Path(def_kind.unwrap_or(DefKind::Builtin)),  // NEW
        ty,
    }
}
```

The current code extracts `name: Spur` and uses `HirExprKind::Path(name)`. Change to use the `DefKind` from `typed_defs`.

### 2i. Update infer_expr Field handling

The `Field { name: Spur }` variant currently stores a Spur for the field name. This stays as-is — fields are name-referenced, not ID-referenced (they're dependent on the receiver type).

### 2j. Update Startup handling

In check_items, for `ProgramItem::Startup(block)`:
```rust
ProgramItem::Startup(block) => {
    let mut local_types = decl_types.clone();
    let (_, hir_block) = self.infer_block(block, &mut local_types);
    self.startup_items.push(HirItem::Startup(hir_block));
}
```

## Step 3: Update session.rs

Add `typed_defs` to the TypeChecker::new call:
```rust
let type_checker = TypeChecker::new(&resolutions, &modules, arena, &typed_defs);
```

## Step 4: Update test helpers

In `type_check.rs` test helpers (`type_check_source`, `type_check_to_hir`):
- Pass `&typed_defs` to `TypeChecker::new`
- Update any test that directly accesses `hir.items` to use `hir.proc_table` / `hir.binding_table`

In `mir.rs` test helper `lower_to_mir`:
- Update to pass `&typed_defs` through to TypeChecker
- Update any HirProgram access patterns

## Verify

```bash
cargo build -p rail-core 2>&1
```

Build must succeed. Return the output.

---

ASSISTANT:
I'll start by reading the relevant files to understand the current state before making changes.

---

ASSISTANT:
Let me continue reading the rest of the test file and other relevant files.

---

ASSISTANT:
Let me check the resolver and how `typed_defs` is produced, plus check what else references `hir_items` or `HirItem::ProcDef`.

---

ASSISTANT:
Let me read the optimizer/mir.rs and the relevant resolver section to understand the full picture.

---

ASSISTANT:
Now I have a thorough understanding of all the files involved. Let me also quickly check the MIR tests to understand what access patterns need updating.

---

ASSISTANT:
I have a thorough understanding of everything needed. Let me now implement the changes systematically.

---

ASSISTANT:
Now let me implement. Starting with `hir.rs`:

---

ASSISTANT:
Now let me update `type_check.rs`:

---

ASSISTANT:
Now update `check_items` — bindings go into `binding_table`, startup goes into `startup_items`:

---

ASSISTANT:
Now update the `FieldValue::Ref` case in `check_init_expr`:

---

ASSISTANT:
Now update the test helpers. First `type_check_source`:

---

ASSISTANT:
Now update the first test `test_hir_literal_int`:

---

ASSISTANT:
Now update `session.rs`:

---

ASSISTANT:
Now update `mir.rs`. First, add imports:

---

ASSISTANT:
Now add a helper method and update `lower()` and `lower_item()`:

---

ASSISTANT:
Now update the `lower_expr` for `Path` to use `DefKind`:

---

ASSISTANT:
Now remove the unused `ItemResult` enum:

---

ASSISTANT:
Now update the test helper `lower_to_mir`:

---

ASSISTANT:
Let me check if there are any other files that reference `HirItem::ProcDef` or `hir.items`:

---

ASSISTANT:
Let me build now to see what errors remain:

---

ASSISTANT:
Let me fix the `Spur` import and the `Default` issues:

---

ASSISTANT:
Build succeeds. Let me run the tests to verify:

---

ASSISTANT:
The borrow issue is because `MirLower` stores table references. Let me restructure to pass them through the method chain instead:

---

ASSISTANT:
Now update `lower()` to take table references and pass them through:

---

ASSISTANT:
Now update `lower_block` and `lower_expr` to accept and pass through table references:

---

ASSISTANT:
Now update the Path and Call arms inside `lower_expr` to use the table parameters:

---

ASSISTANT:
Now I need to check for any recursive calls inside `lower_expr` that need the table references. Let me scan the file:

---

ASSISTANT:
There are many recursive call sites inside `lower_expr` that need the table parameters. Let me fix them all at once:

---

ASSISTANT:
I need to add table parameters to all recursive calls inside `lower_expr` and `lower_if`. Let me fix them in blocks:

---

ASSISTANT:
Now update the `lower_if` signature and its internal calls:

---

ASSISTANT:
Now update the test helper in mir.rs:

---

ASSISTANT:
The binding test fails because stmt-level bindings inside procs don't get registered in `typed_defs`. I need to fix the resolver to register these. Let me check the binding allocation:

---

ASSISTANT:
The issue is that `DefKind::Binding` IDs for stmt-level bindings don't have entries in `ProcTable`/`BindingTable`. The plan's approach loses the Spur name for local bindings. I need to keep the Spur name in Path for MIR lowering to work. Let me adjust `Path` to carry both:

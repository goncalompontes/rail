# Plan: Device Fields + Init Expression HIR

**Phase:** 22
**Date:** 2026-07-09
**Status:** drafted
**Workflow:** standard (plan → execute → verify)

## Decision Trace

| Decision | Topic | Value |
|----------|-------|-------|
| D-01 | Device struct-like modeling | `DeviceDef` gets `fields: SmolVec<Field>` — mirrors `CompDef` exactly |
| D-02 | Constructor param source | `DEVICE_TYPES` table extended to include `&[(&str, Ty)]` per device |
| D-03 | Init HIR representation | Top-level `new TypeName(args)` produces `InitBody { exprs, root }` in `HirProgram.init_bodies` |
| D-04 | Init HIR node type | `MakeComposite { ty, args }` handles both composites and devices — the `Ty` disambiguates |
| D-05 | HIR builder approach | `build_init_body()` builds into a fresh flat pool, reuses existing `build_expr` for positional args, new `build_field_value` for named fields |
| D-06 | Duplicate field check | In type checker, not name resolver — it's a validation concern on init expressions |
| D-07 | Uncovered check | `FieldValue::Inline` return type was not being compared against expected field type — fixed as part of this work |
| D-08 | Const fold scope | Fold `init_bodies` the same way as `proc_bodies` — fold args bottom-up via `for_children_mut` |

## Wave Structure

```
Wave 1 (Data model)
  DeviceDef.fields + DEVICE_TYPES constructor params
       │
       ▼
Wave 2 (Type checker)
  infer_init_expr refactor, duplicate detection, Inline fix
       │
       ▼
Wave 3 (HIR representation)
  InitBody type, HirProgram.init_bodies, HirBuilder.build_init_body
       │
       ▼
Wave 4 (Const folding)
  Extend const_fold to iterate init_bodies
       │
       ▼
Wave 5 (Tests + verification)
  Type checker tests, HIR builder tests, const fold tests, full build
```

---

## Wave 1: Data Model — DeviceDef.fields

**Files:** `recode/ty.rs`, `recode/env.rs`, `recode/store.rs`
**D-XX trace:** D-01, D-02
**Estimated effort:** ~30 lines

### Step 1.1 — Add fields to DeviceDef (ty.rs)

```rust
#[derive(Debug, Default)]
pub struct DeviceDef {
    pub kind: DeviceKind,
    pub fields: SmolVec<Field>,        // ← NEW: constructor params
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
}
```

Since `SmolVec` has an empty default, existing DeviceDef constructions that don't set `fields` compile unmodified (but will be updated in the tests for accuracy).

### Step 1.2 — Extend DEVICE_TYPES (env.rs)

Change from 3-tuple to 4-tuple — constructor params inserted between `kind` and `methods`:

```rust
// Before: (type_name, kind, [(method_name, [(param_name, param_ty)])])
// After:  (type_name, kind, [(field_name, field_ty)], [(method_name, [(param_name, param_ty)])])

const DEVICE_TYPES: &[(&str, DeviceKind, &[(&str, Ty)], &[(&str, &[(&str, Ty)])])] = &[
    ("turnout", DeviceKind::Turnout, &[("pin", Ty::Int), ("addr", Ty::Int)],
     &[("throw", &[]), ("close", &[])]),
    ("signal",  DeviceKind::Signal,  &[("pin", Ty::Int), ("addr", Ty::Int)],
     &[("red", &[]), ("green", &[]), ("amber", &[])]),
    ("sensor",  DeviceKind::Sensor,  &[("pin", Ty::Int)],
     &[("wait", &[])]),
    ("loco",    DeviceKind::Loco,    &[("addr", Ty::Int)],
     &[("forward", &[("speed", Ty::Int)]), ("reverse", &[("speed", Ty::Int)]),
       ("stop", &[]), ("set_speed", &[("speed", Ty::Int)]),
       ("function_on", &[("n", Ty::Int)]), ("function_off", &[("n", Ty::Int)])]),
    ("roster",  DeviceKind::Roster,  &[],
     &[]),
];
```

Constructor param source (from `semantic/env.rs` — validates against physical EXRAIL hardware):

| Device | Constructor fields |
|--------|-------------------|
| `turnout` | `pin: Int, addr: Int` |
| `signal` | `pin: Int, addr: Int` |
| `sensor` | `pin: Int` |
| `loco` | `addr: Int` |
| `roster` | *(none)* |
| `ImplicitLoco` | *(none)* — registered separately in `register_builtins()` |

### Step 1.3 — Update register_builtins() (env.rs)

The loop variable changes from `(type_name, kind, methods)` to `(type_name, kind, fields, methods)`:

```rust
for (type_name, kind, fields, methods) in DEVICE_TYPES {
    let id = self.store.allocate_device();

    let method_defs: SmolVec<(Spur, Id<ProcDef>)> = methods
        .iter()
        .map(|(method_name, params)| {
            let proc = ProcDef {
                kind: ProcKind::Proc,
                name: interner::intern(method_name),
                params: iter::once(Param(interner::intern("self"), Ty::Device(id)))
                    .chain(params.iter().map(|(param_name, param_ty)| {
                        Param(interner::intern(param_name), *param_ty)
                    }))
                    .collect(),
                ret: Some(Ty::Unit),
            };
            (interner::intern(method_name), self.store.insert_proc(proc))
        })
        .collect();

    let def = DeviceDef {
        kind: *kind,
        fields: fields.iter()
            .map(|(name, ty)| Field(interner::intern(name), *ty))
            .collect(),
        methods: method_defs,
    };
    self.store.define_device(&id, def);
    module.namespace.insert_type(name, Ty::Device(id));
}
```

ImplicitLoco gets `fields: SmolVec::new()` — no constructor params.

### Step 1.4 — Update store.rs tests

The 3 device tests (`device_def_round_trip`, `device_def_with_methods`, `insert_device_returns_id`) construct `DeviceDef` struct literals. Add `fields: SmolVec::new()` to each for accuracy.

### Verification

- `cargo build -p rail-core` passes
- Existing tests pass (device type table, store round-trip, env smoke tests)

---

## Wave 2: Type Checker — infer_init_expr Refactor

**Files:** `recode/error.rs`, `recode/ctx.rs`, `recode/typechecker.rs`
**D-XX trace:** D-06, D-07
**Estimated effort:** ~55 lines

### Step 2.1 — Add DuplicateFieldName error variant (error.rs)

```rust
/// Duplicate field name in a named-field constructor.
DuplicateFieldName {
    field_name: SpurPath,
},
```

### Step 2.2 — Add init_fields() helper to ModuleCtx (ctx.rs)

Returns the field slice for either a composite or device type, for use during constructor validation:

```rust
/// Get the field definitions of a constructable type (composite or device).
/// Returns `None` for non-constructable types (procs, scalars, etc.).
#[must_use]
pub fn init_fields(&self, ty: Ty) -> Option<&[Field]> {
    match ty {
        Ty::Composite(id) => Some(&self.store.comp(id).fields),
        Ty::Device(id) => Some(&self.store.device(id).fields),
        _ => None,
    }
}
```

### Step 2.3 — Refactor infer_init_expr (typechecker.rs)

**Remove the `Ty::Device(_) => return comp_ty` shortcut.** The function currently returns `comp_ty` for devices without any validation. After this change, both composites and devices go through the same validation path.

```
Before:                    After:
┌─────────────────┐       ┌─────────────────┐
│ resolve type    │       │ resolve type    │
│ match ty:       │       │ match ty:       │
│  Composite(id)  │       │  Composite(id)  │
│  Device(_) → ret │  ⇒   │  Device(id)     │
│  _ → error     │       │  _ → error      │
│ validate fields │       │ get fields from │
│ return comp_ty  │       │   ctx.init_fields│
└─────────────────┘       │ validate fields  │
                          │ return comp_ty   │
                          └─────────────────┘
```

The validation logic after the match is identical for both — field count, arg type checking, field name lookups.

**Add duplicate field name detection** — In the `InitKind::Named` branch, before the main validation loop:

```rust
// Check for duplicate field names
let mut seen: HashSet<Spur> = HashSet::new();
for fi in fields.iter() {
    if !seen.insert(fi.name.name) {
        ctx.errors.push(CompileError::new(
            CompileErrorKind::DuplicateFieldName {
                field_name: SpurPath::from(&fi.name),
            },
            fi.name.span,
        ));
    }
}
```

**Fix `FieldValue::Inline` return type check** — The inline init is type-checked but its result type is never compared against the expected field type. Fix:

```rust
ast::FieldValue::Inline(sub_init) => {
    let found = Self::infer_init_expr(ctx, sub_init);
    if !found.is_error() && found != expected {
        ctx.errors.push(CompileError::new(
            CompileErrorKind::InitArgType { index: idx, expected, found },
            sub_init.span,
        ));
    }
}
```

### Complete checklist of constructor validation

After Wave 2, the following checks exist for both composites AND devices:

| # | Check | Positional | Named | How |
|---|-------|-----------|-------|-----|
| 1 | Type exists and is constructable | ✓ | ✓ | `resolve_type()` → match `Composite`/`Device` |
| 2 | Arg count matches field count | ✓ | ✓ | `fields.len() != fields_len` |
| 3 | Each arg type matches field type | ✓ | ✓ | `infer_expr` + compare, or `try_bind` + compare |
| 4 | Field names exist on type | — | ✓ | `field_index()` returning `None` |
| 5 | No duplicate field names | — | ✓ | **NEW** — `HashSet<Spur>` scan |
| 6 | Inline sub-init return type checked | — | ✓ | **FIX** — was missing |
| 7 | Unknown field names rejected | — | ✓ | `field_index()` returning `None` → `FieldNotFound` error |

### Verification

- `cargo build -p rail-core` passes
- Init validation errors correctly emitted for both composites and devices:
  - Wrong arg count on device constructor
  - Wrong arg type on device constructor
  - Unknown field name on device constructor
  - Duplicate field names
  - Inline sub-init type mismatch

---

## Wave 3: HIR Representation — InitBody

**Files:** `recode/hir.rs`, `recode/hir.rs` (HirBuilder), `recode/module_tree.rs`
**D-XX trace:** D-03, D-04, D-05
**Estimated effort:** ~100 lines

### Step 3.1 — Add InitBody struct (hir.rs)

```rust
/// The typed expression tree for a top-level init expression.
///
/// Top-level `let x = new TypeName(args)` bindings produce an `InitBody`
/// stored in `HirProgram.init_bodies`. The expression tree uses a flat
/// pool (same pattern as `ProcHir.exprs`) for uniformity with procedure
/// bodies, enabling the constant folding pass to iterate them unchanged.
pub struct InitBody {
    /// Flat expression pool for this init expression tree.
    /// Includes all nested inline inits and field references.
    pub exprs: IdVec<HirExpr>,
    /// The root expression — a `MakeComposite` (or a literal for consts).
    pub root: Id<HirExpr>,
}
```

### Step 3.2 — Add init_bodies to HirProgram (hir.rs)

```rust
pub struct HirProgram {
    pub store: DefStore,
    pub proc_bodies: IdMap<ProcDef, ProcHir>,
    pub startup_proc: Option<Id<ProcDef>>,
    pub init_bodies: IdMap<BindDef, InitBody>,  // NEW
}
```

The `IdMap<BindDef, InitBody>` maps each binding declaration to its initializer expression tree. When the MIR lowerer (future work) encounters a `BindRef`, it looks up the binding in `init_bodies` to find the folded value.

### Step 3.3 — Add build_init_body to HirBuilder (hir.rs)

In `HirBuilder::build()`, add an `init_bodies: IdMap<BindDef, InitBody>` accumulator and process `ProgramItem::Binding` items:

```rust
pub fn build(mut self) -> HirProgram {
    let mut proc_bodies = IdMap::new();
    let mut init_bodies = IdMap::new();       // NEW
    let mut startup_proc = None;

    let file_ids: Vec<ModuleId<'prog>> = self.modules.ids()
        .filter(|&id| matches!(self.modules[id], ModuleKind::File(_)))
        .collect();

    for &module_id in &file_ids {
        let ModuleKind::File(ref module) = self.modules[module_id] else {
            continue;
        };
        for item in module.program.items {
            match item {
                // NEW: process init bindings
                ProgramItem::Binding(def) => {
                    if let ast::BindingKind::Init(init) = &def.value {
                        if let Some(&bind_id) = module.binds.get(&def.id) {
                            let body = self.build_init_body(module, init);
                            init_bodies.insert(bind_id, body);
                        }
                    }
                }
                // ... existing Proc/Route/Automation/Startup unchanged ...
                _ => {}
            }
        }
    }

    let store = std::mem::take(self.store);
    HirProgram {
        store,
        proc_bodies,
        startup_proc,
        init_bodies,              // NEW
    }
}
```

Two new methods on `HirBuilder`:

```rust
/// Build an InitBody from a top-level InitExpr.
/// Produces a MakeComposite for constructors (composite or device),
/// with all arguments built into the same flat pool.
fn build_init_body(
    &self,
    module: &FileModule<'prog>,
    init: &ast::InitExpr<'prog>,
) -> InitBody {
    let mut exprs = IdVec::new();
    let root = self.build_init_expr(&mut exprs, module, init);
    InitBody { exprs, root }
}

/// Recursively build an init expression (for top-level inits and inline sub-inits).
fn build_init_expr(
    &self,
    exprs: &mut IdVec<HirExpr>,
    module: &FileModule<'prog>,
    init: &ast::InitExpr<'prog>,
) -> Id<HirExpr> {
    let ty = self.nodes.get(&init.ty.path.id).copied().unwrap_or(Ty::Error);
    let args: Arc<[Id<HirExpr>]> = match &init.kind {
        InitKind::Positional(args) => {
            args.iter()
                .map(|a| self.build_expr(exprs, a))
                .collect()
        }
        InitKind::Named(fields) => {
            // Get field order from type definition
            let fields_slice: Arc<[Field]> = match ty {
                Ty::Composite(id) => self.store.comp(id).fields.iter().copied().collect(),
                Ty::Device(id) => self.store.device(id).fields.iter().copied().collect(),
                _ => Arc::new([]),
            };
            // Build args in declaration order
            fields_slice.iter()
                .map(|Field(name, _)| {
                    fields.iter()
                        .find(|fi| fi.name.name == *name)
                        .map(|fi| self.build_field_value(exprs, module, &fi.value))
                        .unwrap_or_else(|| {
                            // Missing field — error node (shouldn't reach here if typeck runs)
                            let id = exprs.allocate();
                            exprs.assign(&id, HirExpr {
                                kind: HirExprKind::Lit(Literal::Unit),
                                ty: Ty::Error,
                                span: init.span,
                            });
                            id
                        })
                })
                .collect()
        }
    };
    let id = exprs.allocate();
    exprs.assign(&id, HirExpr {
        kind: HirExprKind::MakeComposite { ty, args },
        ty,
        span: init.span,
    });
    id
}

/// Build a field value expression (Ref or Inline) into the pool.
fn build_field_value(
    &self,
    exprs: &mut IdVec<HirExpr>,
    module: &FileModule<'prog>,
    value: &ast::FieldValue<'prog>,
) -> Id<HirExpr> {
    match value {
        ast::FieldValue::Ref(ident) => {
            let id = exprs.allocate();
            let ty = self.nodes.get(&ident.id).copied().unwrap_or(Ty::Error);
            let kind = match self.resolved.get(&ident.id) {
                Some(ResolvedKind::BindRef(bind_id)) => {
                    HirExprKind::BindRef { name: ident.name, id: *bind_id }
                }
                _ => HirExprKind::Lit(Literal::Unit),
            };
            exprs.assign(&id, HirExpr { kind, ty, span: ident.span });
            id
        }
        ast::FieldValue::Inline(sub_init) => {
            self.build_init_expr(exprs, module, sub_init)
        }
    }
}
```

### Key design rules

- `MakeComposite` handles both composites and devices — the `Ty` field disambiguates (`Ty::Composite(id)` vs `Ty::Device(id)`)
- All expressions for a single init tree live in one flat pool (including nested inline inits)
- `build_expr` is reused for positional args (it already handles Lit, Path, Binary, etc.)
- `FieldValue::Ref(ident)` produces a `BindRef` — the resolution comes from `self.resolved`
- `FieldValue::Inline(sub_init)` recurses via `build_init_expr`

### Verification

- `cargo build -p rail-core` passes
- Init bodies are correctly constructed for both composites and devices

---

## Wave 4: Constant Folding — init_bodies

**Files:** `recode/const_fold.rs`
**D-XX trace:** D-08
**Estimated effort:** ~10 lines

### Step 4.1 — Extend const_fold to iterate init_bodies

```rust
/// Run constant folding on every procedure body and init body in the program.
pub fn const_fold(program: &mut HirProgram) {
    // Fold procedure bodies
    for phir in program.proc_bodies.iter_mut() {
        const_fold_proc(phir);
    }

    // Fold init bodies (top-level bindings with new TypeName(args))
    for (_, body) in program.init_bodies.iter_mut() {
        // Walk all exprs and fold each root expression's children first
        for id in body.exprs.ids() {
            if id == body.root {
                // Only fold the root — its children are visited via for_children_mut
                const_fold_expr(&mut body.exprs, id);
            }
        }
    }
}
```

Wait — this double-visits expressions. The children of the root are visited via `for_children_mut`, but they're also in `body.exprs.ids()`. Since folding is idempotent, double visits are harmless. But for cleanliness:

```rust
pub fn const_fold(program: &mut HirProgram) {
    for phir in program.proc_bodies.iter_mut() {
        const_fold_proc(phir);
    }
    for (_, body) in program.init_bodies.iter_mut() {
        const_fold_init_body(body);
    }
}

fn const_fold_init_body(body: &mut InitBody) {
    // Walk the root expression; for_children_mut recurses into children
    const_fold_expr(&mut body.exprs, body.root);
}
```

The existing `const_fold_expr` function already handles `MakeComposite` via `for_children_mut` (its args are visited as children) and can fold literal args. No changes needed to the folding logic itself — `MakeComposite` children get folded bottom-up.

### Verification

- Init body args are folded (e.g. `new Sensor(2 + 3)` → `new Sensor(5)`)
- Nested inits are folded (e.g. inline sub-inits)
- Non-constant args are left unfolded
- Idempotent — second pass produces no changes

---

## Wave 5: Tests + Verification

**Files:** `recode/typechecker.rs`, `recode/hir.rs`, `recode/const_fold.rs`
**Estimated effort:** ~120 lines

### Step 5.1 — Type checker tests

Test `infer_init_expr` for device constructors:

- Device positional init with correct args → no errors
- Device positional init with wrong arg count → `InitArgCount` error
- Device positional init with wrong arg type → `InitArgType` error
- Device named init with correct fields → no errors
- Device named init with unknown field → `FieldNotFound` error
- Device named init with duplicate fields → `DuplicateFieldName` error
- Device named inline sub-init with wrong type → `InitArgType` error (the fix for D-07)
- Composite named init with duplicate fields → `DuplicateFieldName` error

### Step 5.2 — HIR builder tests

Test `build_init_body` output:

- `new Sensor(pin)` → `MakeComposite { ty: Device(sensor_id), args: [BindRef(pin)] }`
- `new Turnout(3, 5)` → `MakeComposite { ty: Device(turnout_id), args: [Lit(Int(3)), Lit(Int(5))] }`
- `new Point { x: 1, y: 2 }` → `MakeComposite { ty: Composite(point_id), args: [Lit(Int(1)), Lit(Int(2))] }` (in declaration order)
- `new Outer { inner: new Inner(42), flag: f }` → nested MakeComposite with BindRef

### Step 5.3 — Const folding tests

Test folding of init bodies:

- `new Sensor(2 + 3)` → arg folded to `Lit(Int(5))`
- `new Turnout(pin, 3 + 4)` → second arg folded to `Lit(Int(7))`, first arg stays `BindRef(pin)`
- Idempotency — second pass is stable

### Step 5.4 — Full build check

```
cargo build -p rail-core    # zero errors
cargo test -p rail-core     # all tests pass
```

### Acceptance Criteria

- [ ] All 5 device types have constructor fields in DEVICE_TYPES
- [ ] `DeviceDef.fields` mirrors `CompDef.fields`
- [ ] Type checker validates device constructors identically to composites (field count, types, names, duplicates, inline sub-init return types)
- [ ] `DuplicateFieldName` error emitted for duplicate named fields
- [ ] `InitBody` with flat pool exists in HIR
- [ ] `HirProgram.init_bodies` populated from top-level `BindingKind::Init`
- [ ] `HirBuilder.build_init_body` handles positional + named + inline sub-inits
- [ ] `MakeComposite` used for both composite and device construction
- [ ] Const folding iterates `init_bodies` and folds args bottom-up
- [ ] `cargo build -p rail-core` clean
- [ ] `cargo test -p rail-core` passes

---

## File Summary

| File | Change | Est. Lines |
|------|--------|-----------|
| `recode/ty.rs` | Add `fields: SmolVec<Field>` to `DeviceDef` | +1 |
| `recode/env.rs` | Extend `DEVICE_TYPES` to 4-tuple, update `register_builtins()` | +20 |
| `recode/store.rs` | Update test DeviceDef constructions | +4 |
| `recode/error.rs` | Add `DuplicateFieldName` variant | +5 |
| `recode/ctx.rs` | Add `init_fields()` helper | +8 |
| `recode/typechecker.rs` | Remove device shortcut, add duplicate detection, fix Inline return check | +35 |
| `recode/hir.rs` | Add `InitBody`, `HirProgram.init_bodies`, `build_init_body` | +100 |
| `recode/const_fold.rs` | Extend to iterate `init_bodies` | +15 |
| **Tests** | Type checker, HIR builder, const fold | +120 |
| **Total** | | **~310 lines** |

---

## Out of Scope

- Field access on device values (`device.field`) — not a user-facing feature
- Duplicate field check on composite TYPE definitions (separate concern from constructor validation)
- `Value` enum for runtime constant values (future work — this phase only ensures init expressions exist in HIR for folding)
- MIR lowering of init bodies (BindRef → inline constant lookup)
- Codegen integration

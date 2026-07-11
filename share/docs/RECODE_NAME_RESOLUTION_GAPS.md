# Recode Name Resolution Gaps

Analysis of `resolve.rs`, its supporting modules, and what the parser/AST produces.
Reviewed: 2026-07-08

---

## Summary: What the resolver does

The `Resolve` pass (Pass 3 in `env.rs:122-127`) walks every file module and records
`NodeId → BindId` mappings in `module.binds`. It operates on the rib stack for
lexical scoping. Its output is consumed by the type checker via `ModuleCtx::try_bind`.

It does NOT resolve proc names, type names, or module-qualified paths — those are
handled through the `Namespace` at type-check time. The resolver's scope is *variable
binding resolution only*.

---

## Gap 1: `CompositeItem::Actor` is silently skipped

**Severity: BLOCKER**

**Location:** `resolve.rs:103-107`

```rust
fn walk_comp(...) {
    for item in def.items {
        if let CompositeItem::Proc(method) = item {
            self.walk_proc(store, module, method);
        }
        // CompositeItem::Actor is silently dropped here
    }
}
```

**What's missing:** `CompositeItem::Actor` contains an `ActorDef` with one or more
`ActorState`s, each containing transitions with optional condition and action
expressions (`ActorTransition.condition: Option<Expr>`,
`ActorTransition.action: Option<Expr>`). These expressions are never walked,
so any variable references inside them are never recorded in `module.binds`.

**Impact:** If an actor transition action references a local variable or parameter,
the reference will be missing from `module.binds`. The type checker will not be
able to look up its type.

**What should happen:** `walk_comp` should also match `CompositeItem::Actor`,
iterate its states and transitions, and call `self.walk_expr` on each
`condition` and `action` expression. (Note: state names and transition targets
are identifiers that probably belong in a separate state namespace — see Gap 7.)

**Suggested approach:**
- Add a `walk_actor` method (or inline in `walk_comp`)
- For each state, push a rib, register state names (or transition targets) in
  an appropriate namespace, and walk condition/action expressions
- Pop the rib after each state

---

## Gap 2: No implicit `self` binding in composite methods

**Severity: BLOCKER**

**Location:** `resolve.rs:104-105`

`walk_comp` calls `walk_proc` for each method, but `walk_proc` only registers the
method's explicit parameters. It does not inject an implicit `self` binding.

**What's missing:** Methods on composites need a way to reference the composite's
fields. In most languages this is done via an implicit `self` (or `this`) parameter.
Without it, `self.signal` or just `signal` (if fields are in scope) will not resolve.

**Impact:** Composite methods cannot reference the composite's own fields. This
makes composite methods effectively useless for accessing instance data.

**What should happen:** Before iterating the method's parameters, `walk_comp`
(or `walk_proc` when called from a method context) should inject a `self`
binding into the rib stack. The binding should point to the composite instance
type (`Ty::Composite(comp_id)`).

**Suggested approach:**
- In `walk_comp`, before calling `walk_proc`, push a rib and insert a `self`
  binding with `Ty::Composite(comp_id)`
- Alternatively, have `walk_comp` inject the binding directly into the rib stack
  that `walk_proc` will push onto (i.e., inject before `walk_proc` pushes its own rib)
- The `self` identifier should be in scope for the method body

There are two design options:
1. **Explicit `self` keyword** — inject binding for `self` into the rib stack
2. **Field hoisting** — inject bindings for all composite fields directly into
   the method's scope (like Rust's `self.field` vs `field`)

Option 1 is simpler and more explicit. Option 2 is more ergonomic but risks
shadowing. Recommend option 1.

---

## Gap 3: Multi-segment paths silently ignored in expressions

**Severity: MODERATE (non-blocker, but silent failure)**

**Location:** `resolve.rs:257`

```rust
fn resolve_path(...) {
    if path.segments.len() == 1 {
        let name = path.segments[0].name;
        if let Some(&(bind_id, _)) = self.bindings.lookup(name) {
            module.binds.insert(expr_id, bind_id);
        }
    }
    // Multi-segment paths (len > 1) silently fall through
}
```

**What's missing:** Paths like `foo::bar` in expression position are silently
dropped. This includes:
- Module-qualified proc calls: `foo::bar()`
- Module-qualified variable references: `let x = foo::bar`

**Impact:** Silent — no error is produced. These paths will simply have no entry
in `module.binds`, and the type checker may produce confusing "unresolved name"
errors instead of "unknown module" or similar.

**What should happen:** Ideally, multi-segment paths should be resolved by
walking the module tree. The first N-1 segments are module path components,
and the last segment is resolved in the target module's namespace. The
`Namespace` already has `resolve_proc_path` and `lookup_type_path` methods
for this — but the resolver doesn't call them.

However, since the Resolve pass only records variable bindings, and
module-qualified references resolve to proc/type definitions (not variables),
perhaps this is intentional. The type checker could handle it.

**Suggested approach (minimum):** At minimum, emit a TODO comment or track it.
For a proper fix, the resolver could:
- Walk the first segment as a module/import lookup
- If found, continue walking segments through the module tree
- Record the final resolved entity (proc or type) in a new side table
  (e.g., `module.proc_refs: HashMap<NodeId, Id<ProcDef>>`)

This is closely related to whether the resolver should resolve proc names
(see Gap 4 discussion).

---

## Gap 4: Proc name references in expressions are not recorded in binds

**Severity: NON-BLOCKER (by design)**

**Location:** `resolve.rs:251-263`

When a user writes `my_proc()` in an expression, the path `my_proc` goes through
`resolve_path`, which only looks in `self.bindings` (the variable rib stack).
Proc names are NOT in the rib stack — they're in the module's `namespace.procs`.

**Design rationale:** This is intentional. The resolver only handles *variable*
binding resolution (BindId → type lookup). Proc and type names are resolved
through the `Namespace` at type-check time, via `ModuleCtx::resolve_proc` and
`ModuleCtx::resolve_type`.

The type checker already has access to `namespace` and `binds` separately.
It can distinguish between "this path resolved to a variable" vs "this path
should be a proc name" by trying `binds` first, then falling back to
`namespace.resolve_proc_name`.

**No change needed** — but document this convention clearly so the type checker
knows to attempt fallback resolution.

---

## Gap 5: `walk_route_or_auto` injects `loco` as `Ty::Unit` placeholder

**Severity: MODERATE (known TODO)**

**Location:** `resolve.rs:84-85`

```rust
// inject `loco` binding as a placeholder (will be Ty::Loco later)
let loco_id = store.allocate_bind();
store.define_bind(&loco_id, crate::recode::ty::BindDef(crate::recode::ty::Ty::Unit));
```

**What's missing:** There's no `Ty::Loco` variant yet. Any type inference that
touches the `loco` binding will see `Ty::Unit` and produce wrong results.

**Impact:** If the type checker attempts to unify or infer the type of
`loco` before `Ty::Loco` is added, it will silently treat it as `Unit`.
This will cause confusing type errors downstream (e.g., "type mismatch:
expected `Unit`, found `Int`" when the user did `loco.forward(...)`).

**Suggested approach:** Either:
- Add `Ty::Loco` to the `Ty` enum now (even if it's not fully wired), or
- Add a `Ty::Unknown` variant that represents "not yet determined" and will
  cause a clear error if used before being resolved

---

## Gap 6: `walk_proc` uses `zip` which silently truncates on mismatch

**Severity: LOW (robustness)**

**Location:** `resolve.rs:67`

```rust
for (ast_param, Param(name, ty)) in def.params.iter().zip(proc.params.clone().iter()) {
```

**What's missing:** If the number of AST parameters differs from the number of
store parameters (which shouldn't happen, but could due to a bug), `zip` will
silently stop at the shorter iterator. No error is produced.

**Impact:** Silent param dropping — a param that was declared but not registered
(edge case) would have no entry in the rib stack. The user would get "unresolved
name" for referencing that parameter in the body.

**Suggested approach:** Assert equal lengths before zipping, or use `zip_eq` from
`itertools` (which panics on mismatch). Since this would indicate an internal
compiler bug (not user error), a panic is appropriate.

---

## Gap 7: No state name namespace for actors

**Severity: MODERATE (depends on Gap 1 fix)**

**Location:** `resolve.rs` — actors are not walked at all (Gap 1), but even
when they are, there's no state namespace.

**What's missing:** Actors have named states, and transitions target states by
name. The AST comment in `ast.rs:562-564` says: "the state name goes into the
*state* namespace (separate from both types and values) during name resolution."
But neither the resolver nor the namespace implements this.

**Impact:** State names in transition targets (`Active` in
`state Idle on sensor.active => Active`) cannot be resolved.

**Suggested approach:**
- Add a third namespace to `Namespace` (e.g., `states: HashMap<Spur, NodeId>`)
  or a per-actor rib stack
- In the actor walker, register state names as they are encountered
- Resolve transition targets against this namespace
- Produce errors for unknown state targets

---

## Gap 8: Startup blocks have no `loco` binding

**Severity: LOW (debatable — may be by design)**

**Location:** `resolve.rs:48-50`

```rust
ProgramItem::Startup(block) => {
    this.walk_block(store, module, block)
}
```

**What's missing:** Unlike Route and Automation blocks (which get `loco` injected
in `walk_route_or_auto`), Startup blocks are walked directly via `walk_block`
without any implicit `loco` binding.

**Design question:** Is `startup` a task context where `loco` makes sense?
- If yes: `loco` should be injected here too
- If no: this is correct as-is

The `startup` block is semantically an initialization sequence that runs when
the system boots. It's not a concurrent task that "has" a loco. So omitting
`loco` seems correct. However, if startup blocks are allowed to `launch` or
`fork` tasks that need loco context, the user would need to be explicit about
which loco to use.

**No change needed** unless design decisions change.

---

## Gap 9: `resolve_path` only inserts on successful lookup — no error for unresolved

**Severity: LOW (by design, but worth noting)**

**Location:** `resolve.rs:259-261`

```rust
if let Some(&(bind_id, _)) = self.bindings.lookup(name) {
    module.binds.insert(expr_id, bind_id);
}
```

**What's missing:** If a name is not found in any rib, nothing happens. The
expression's NodeId simply has no entry in `module.binds`. No error is
recorded at resolve time — the type checker is expected to produce the
unresolved-name error.

**Impact:** This pushes error reporting to the type checker, which is fine.
But if the type checker doesn't have robust "unknown variable" error handling,
the user may see confusing errors (e.g., `try_bind` returns `None`, and the
type checker silently proceeds with `Ty::Error` or panics).

**No change needed** — but document the contract: the type checker must handle
`try_bind` returning `None` for genuinely unresolved names and produce a
clear diagnostic.

---

## Gap 10: `unwrap()` on `lookup_proc` in `walk_proc`

**Severity: MODERATE (fragile)**

**Location:** `resolve.rs:66`

```rust
let proc = store.proc(*module.namespace.lookup_proc(*def.name).unwrap());
```

**What's missing:** `lookup_proc` returns `Option<&Id<ProcDef>>`. The `unwrap()`
assumes the proc was registered during the `declare` pass. If the declare pass
registered a different set of items than the resolve pass iterates (e.g., due
to a filter mismatch), this panics.

**Impact:** Panic (internal compiler error) on otherwise valid programs if
declare and resolve get out of sync.

**Suggested approach:** Replace `unwrap()` with `expect("proc {name} was declared
but not found in namespace")` to at least provide a clear message. Or use a
pattern where the resolve pass shares the same iteration logic as declare so
they can't diverge.

---

## Gap 11: `BindingKind::Const` expression paths not resolved for field references

**Severity: LOW (non-blocker)**

**Location:** `resolve.rs:116-119`

```rust
match &def.value {
    BindingKind::Const(expr) => self.walk_expr(store, module, expr),
    BindingKind::Init(init_expr) => self.walk_init_expr(store, module, init_expr),
}
```

`walk_expr` correctly walks into sub-expressions. But `walk_init_expr` handles
`FieldValue::Ref` (line 143) explicitly by looking up the ident in the rib stack
and recording it in `module.binds`. `FieldValue::Inline` (line 148) recursively
calls `walk_init_expr`.

**What's actually missing?** Nothing obviously wrong here. Both `Const` expressions
and `Init` field references get walked. Marking this as "inspected and correct."

---

## Gap 12: Binding definitions for `loco` use `allocate_bind` + `define_bind` separately

**Severity: LOW (style)**

**Location:** `resolve.rs:84-85`

```rust
let loco_id = store.allocate_bind();
store.define_bind(&loco_id, BindDef(Ty::Unit));
```

While `allocate_bind` + `define_bind` works, the store also has `insert_bind`
which does both at once:
```rust
let loco_id = store.insert_bind(BindDef(Ty::Unit));
```

**No functional gap** — but the two-step pattern is inconsistent with how
`walk_proc` inserts bindings for params (which uses `insert_bind` on line 68).
Consider using `insert_bind` for consistency.

---

## Gaps Checklist Summary

| # | Gap | Severity | Blocker? | File | Lines |
|---|-----|----------|----------|------|-------|
| 1 | `CompositeItem::Actor` skipped | High | **Yes** | `resolve.rs` | 103-107 |
| 2 | No `self` in composite methods | High | **Yes** | `resolve.rs` | 104-105 |
| 3 | Multi-segment paths dropped | Moderate | No | `resolve.rs` | 257 |
| 4 | Proc names not in binds | Low | No* | `resolve.rs` | 251-263 |
| 5 | `loco` typed as `Ty::Unit` placeholder | Moderate | No | `resolve.rs` | 84-85 |
| 6 | `zip` truncates silently | Low | No | `resolve.rs` | 67 |
| 7 | No state name namespace | Moderate | Depends on #1 | — | — |
| 8 | Startup has no `loco` | Low | No | `resolve.rs` | 48-50 |
| 9 | No resolve-time errors for unknowns | Low | No | `resolve.rs` | 259-261 |
| 10 | `unwrap()` on `lookup_proc` | Moderate | No | `resolve.rs` | 66 |
| 11 | Binding init resolution | None | No | `resolve.rs` | 116-124 |
| 12 | Inconsistent bind allocation | Low | No | `resolve.rs` | 84-85, 68 |

\* Gap 4 is by design but must be documented as a contract between resolver and type checker.

---

## Files involved

| File | Purpose | Lines |
|------|---------|-------|
| `recode/resolve.rs` | Name resolution pass | 264 |
| `recode/rib.rs` | Lexical scope stack (RibStack) | 79 |
| `recode/env.rs` | Compilation pipeline (calls Resolve::resolve) | 832 |
| `recode/ty.rs` | Type definitions (Ty, ProcDef, BindDef, etc.) | 104 |
| `recode/store.rs` | Definition store (DefStore) | 174 |
| `recode/namespace.rs` | Namespace management (types, procs, imports) | 249 |
| `recode/ctx.rs` | Type checker context (ModuleCtx) | 101 |
| `recode/typechecker.rs` | Type checker stub (all TODOs) | 125 |
| `recode/module_tree.rs` | FileModule (has `binds` map) | 31 |
| `ast.rs` | All AST node definitions | 801 |
| `parser/program.rs` | Top-level parser (defines ProgramItem variants) | 347 |
| `parser/stmt.rs` | Statement parser (Stmt variants) | 392 |
| `parser/expr.rs` | Expression parser (ExprKind variants) | 367 |
| `parser/composite.rs` | Composite parser (produces CompositeItem::Actor) | 83 |
| `parser/actor.rs` | Actor parser (ActorDef, ActorState, ActorTransition) | 128 |

## Pipeline context

The resolver runs in this order (from `env.rs:110-127`):

```
Pass 0: Parse + directory walk
Pass 1: Register builtins (device types: turnout, signal, sensor, loco, roster)
Pass 2: Declare (allocate IDs for all procs, composites, routes, automations)
Pass 3: Resolve imports
Pass 4: Define (fill in ProcDef, CompDef details including param types)
Pass 5: Resolve name bindings  ← THIS IS WHERE WE ARE
Pass 6: Type check (stub — all TODO)
```

The type checker is currently a stub at `typechecker.rs` — all match arms are
`// TODO:`. This means Gap 1 (actor expressions not walked) won't actually
manifest as a bug until the type checker is implemented. But it WILL manifest
then, so it's a blocker for getting recode fully wired.

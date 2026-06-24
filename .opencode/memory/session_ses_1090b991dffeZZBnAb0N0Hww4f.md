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
Hi, can you think about what a good approach for name resolution would be for our compiler? look into the rustc docs about name resolution and the approach they take and think about how we can have a similar architecture. plan it out fully

---

ASSISTANT:
Now I have a thorough understanding of the codebase. Let me present the plan.

---

## Name Resolution Plan for Rail

### 1. Problem Overview

Name resolution maps every use-site of an identifier to its definition. Rail has these **namespaces** (separate scope stacks, like rustc):

| Namespace | Contains | Examples |
|-----------|----------|----------|
| **Types** | `actor`, `composite`, built-in device types | `Signal`, `Sensor`, `CrossingGate` |
| **Values** | `let` bindings, proc params, composite field params | `sig`, `pin`, `speed` |
| **Modules** | imported `.rail` files | `signals`, `turnouts` |
| **States** | state names inside actors | `Idle`, `Warning`, `Crossing` |

And these **scope boundaries** (where a new `Rib` is pushed):

- Module boundary (file)
- `composite { }` body
- `proc() { }` body  
- Block `{ }` within a function
- `actor { }` (state names scope)
- `let` binding (value namespace shadowing)

### 2. Architecture — rustc's Rib Pattern Adapted

rustc uses a **per-namespace Rib stack**. Each scope boundary pushes a `Rib` (a set of name→def mappings) on the relevant namespace stack. Resolution walks from innermost to outermost rib.

```
struct Rib {
    bindings: HashMap<Spur, ResolvedDef>,
}
```

For Rail, the resolver has:

```
struct Resolver<'bump> {
    // Per-namespace rib stacks
    type_ribs: Vec<Rib>,
    value_ribs: Vec<Rib>,
    state_ribs: Vec<Rib>,   // actor state names
    
    // Module-level data
    modules: HashMap<Spur, ModuleData<'bump>>,
    current_module: Spur,
    
    // Output map
    resolutions: HashMap<NodeId, ResolvedDef>,
    
    // Pre-scanned items (rustc pre-scans blocks for items)
    item_scope: HashSet<Spur>,
}
```

### 3. Two Sub-Phases

**Phase 3a: Import Resolution** (largely exists as skeleton)
- Discover `main.rail` in source directory
- Recursively resolve `import` declarations (like rustc's first pass)
- Build `modules: HashMap<Spur, ModuleData>` — each module's exports
- Detect circular imports (`loading` set already exists)
- For each module, determine which names are `pub` (exported)

**Phase 3b: Full Name Resolution**
- Walk every resolved module's AST top-down (rustc's second pass)
- Maintain rib stacks
- For each `PathExpr` / `Ident` / `Type` → look up in appropriate namespace stack
- Record `NodeId → ResolvedDef` in output map

### 4. Key Architectural Decisions

**A. Attach NodeIds to AST nodes**

Currently `NodeId` exists in the parser but is NOT threaded into AST types. We need to add an `id: NodeId` field to every AST node that needs resolution. The `NodeIdGen` is passed through the parser's `SimpleState`. The simplest approach:

Add a single `id: NodeId` to: `Ident`, `Expr` (for `Path` and `MethodCall`), `PathIdent`, `Type`, `FieldInit` (for the field name), `ActorState` (state names), `ActorTransition` (target name). Or more comprehensively, add it to every node.

Alternative: Use a side-car slotmap approach (rust-analyzer style) where node IDs index into a separate map. This avoids changing AST types but introduces indirection.

**Recommendation**: Add `id: NodeId` directly to `Ident<S>` and `Expr<'bump, S>` (which already have span generics making it cheap). This is the simplest approach and matches rustc's "store span in every node" pattern.

**B. ResolvedDef type**

```
enum ResolvedDef {
    // Top-level definitions
    Proc(Spur),            // proc name
    Composite(Spur),       // composite name
    Binding(Spur),         // let binding
    
    // Nested definitions
    CompositeField(Spur, Spur),   // field name in composite
    Param(Spur),           // proc parameter
    State(Spur, Spur),     // state name (composite name, state name)
    
    // Imported
    Imported(Spur),        // re-exported name from another module
}
```

Or more simply, use an interned definition key or a slotmap index. The key question: what does the type checker need? It needs to know **what kind of definition** the name refers to (a composite? a proc? a value binding? a device instance?) so it can type-check method calls.

**C. Rib Structure**

```
struct Rib {
    bindings: HashMap<Spur, ResolvedDef>,
}
```

`push_rib(namespace)` / `pop_rib(namespace)` on entry/exit of scope boundaries.

**D. Pre-scanning (rustc's item hoisting)**

Rust allows items to be defined *after* use within a block. Rail has a simpler model, but top-level items can be in any order. To handle this:

1. First pass over each module: collect all top-level names into a "module-level" rib
2. Second pass: walk all bodies, resolving names against the accumulated scope

### 5. Resolution Rules per AST Node

| AST Node | Namespace | Lookup Rule |
|----------|-----------|-------------|
| `PathIdent` | Module | First segment: check imports, then current module |
| `ExprKind::Path` | Value + Type | Single ident: check value ribs, then type ribs, then state ribs |
| `ExprKind::Path(foo::bar)` | Module | Resolve `foo` as module, `bar` as exported name |
| `Type` (in params/returns) | Type | Check type ribs (device types, composite names, actor names) |
| `ExprKind::Field` | N/A | Postfix — resolved during type checking, NOT name resolution |
| `ExprKind::MethodCall` | N/A | Postfix — resolved during type checking via method lookup |
| `ActorTransition.target` | State | Check state rib of enclosing actor |
| `FieldValue::Ref` | Value | Check value ribs for the referenced name |
| `FieldInit.name` | N/A | Already resolved — it's a definition, not a use |

**Key insight**: Field access `r.f` and method calls `r.m()` are *postfix* expressions — they're resolved during type checking, not name resolution. Name resolution handles the *prefix* name `r`.

### 6. Import Resolution Algorithm

```
for each module (starting with main.rail):
  for each import in module:
    resolve import path to a file module
    if wildcard: add all exported names of target module to current scope
    if selected: add only the selected names
  collect local top-level names (pub vs private)
```

The existing skeleton in `resolve.rs` has `load_imports` with cycle detection — needs to be completed to actually populate exports and return them.

### 7. Walk Order (full resolution)

```
resolve_program(program):
  // Phase 1: collect all top-level names
  for each item in program.items:
    collect_name(item) → add to module-level type/value ribs
  
  // Phase 2: resolve bodies
  for each item in program.items:
    resolve_item(item)

resolve_item:
  ProcDef     → push param ribs, resolve body block
  CompositeDef → push composite field ribs, push actor state ribs, resolve items
  BindingDecl → resolve initializer expression
  Startup     → resolve block
  Import      → already resolved in Phase 3a
```

### 8. Error Detection

| Error | Trigger |
|-------|---------|
| Unresolved name | Name not found in any namespace rib stack or module imports |
| Ambiguous name | Name found in multiple namespaces (could warn in type namespace) |
| Circular import | Import cycle detected during module loading |
| Module not found | Import path doesn't resolve to a `.rail` file |
| Private import | Imported name not `pub` in source module |

### 9. Data Structures Summary

```rust
// New file: rail-core/src/semantic/names.rs (or keep in resolution.rs)

enum Namespace { Type, Value, State, Module }

struct Rib {
    bindings: HashMap<Spur, ResolvedDef>,
}

struct Resolver<'bump> {
    type_ribs: Vec<Rib>,
    value_ribs: Vec<Rib>,
    state_ribs: Vec<Rib>,
    modules: HashMap<Spur, ModuleData<'bump>>,
    current_module: Spur,

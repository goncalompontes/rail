# RibStack

**File:** `loco-core/src/semantic/check/rib.rs`

The `RibStack` is a scope management data structure used for [[NameResolution]]. It models lexical scoping as a stack of scopes (ribs), following rustc's design.

```mermaid
flowchart TB
    subgraph RibStack["RibStack&lt;BindId&gt;"]
        direction TB
        rib_0["Rib 0: Prelude / globals"]
        rib_1["Rib 1: Proc parameters"]
        rib_2["Rib 2: Block let bindings"]
        rib_3["Rib 3: Innermost block"]

        rib_0 --> rib_1 --> rib_2 --> rib_3
    end

    subgraph Lookup["Lookup: 'turnout'"]
        step1["Check Rib 3: not found"]
        step2["Check Rib 2: not found"]
        step3["Check Rib 1: not found"]
        step4["Check Rib 0: FOUND (prelude)"]

        step1 --> step2 --> step3 --> step4
    end

    subgraph insert["Synthetic Injection"]
        loco["inject_loco() → 'loco' as Ty::Unit<br/>into every proc body outer scope"]
    end

    insert -.-> rib_1

    style step4 fill:#27ae60,color:#fff
    style loco fill:#e74c3c,color:#fff
```

## Rib

```rust
pub struct Rib<T> {
    names: HashMap<Spur, (T, Option<Ident>)>,
}
```

A single scope level. Maps interned names to values of type `T` (typically `BindId`). Optionally stores the original `Ident` for error reporting (missing when inserted synthetically).

### Rib Operations

```rust
fn insert(&mut self, ident: Ident, value: T)      // User-declared name
fn insert_synthetic(&mut self, name: Spur, value: T)  // Compiler-injected name
fn lookup(&self, name: Spur) -> Option<&(T, Option<Ident>)>
```

## RibStack

```rust
pub struct RibStack<T> {
    stack: Vec<Rib<T>>,
}
```

A stack of ribs. The innermost (most recently pushed) rib is checked first; lookup walks outward through parent scopes.

### RibStack Operations

```rust
fn push_rib(&mut self)           // Enter new scope
fn pop_rib(&mut self)            // Exit current scope
fn insert(&mut self, ident, value)  // Insert in innermost rib
fn insert_synthetic(&mut self, name, value)  // Insert compiler-injected name
fn lookup(&self, name) -> Option<...>  // Walk innermost→outermost
```

## Usage Pattern

During [[NameResolution#Pass 6: Resolve|resolve walk]]:

```rust
// Enter proc body
bindings.push_rib();
bindings.insert_synthetic(loco_name, loco_id);  // Inject implicit loco

// Enter block
bindings.push_rib();
bindings.insert(param_name, param_id);           // Register parameter
// ... walk expressions ...
bindings.pop_rib();                              // Exit block

// Exit proc body
bindings.pop_rib();
```

## Three Stack Instances

The `Resolve` struct maintains one `RibStack` for bindings (value namespace). Type and state namespaces are handled via the [[Namespace]] structure rather than separate rib stacks.

## Synthetic Insertions

The most notable synthetic injection is the **implicit loco**:

```rust
fn inject_loco(&mut self, store: &mut DefStore) {
    let loco_name = interner::intern("loco");
    let loco_id = store.allocate_bind();
    store.define_bind(&loco_id, BindDef(Ty::Unit));
    self.bindings.insert_synthetic(loco_name, loco_id);
}
```

This is injected at the start of **every** proc body (including plain `proc`, not just routes/automations), giving every proc an implicit `loco` variable. Currently injected as `Ty::Unit` (not `Ty::Loco`) — see [[KnownIssues]]. This means the synthetic `loco` binding type-checks as `Unit` and provides no device methods.

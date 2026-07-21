# Name Resolution — Env::build()

**File:** `loco-core/src/semantic/env/mod.rs`

The `Env::build()` function runs a 6-pass sub-pipeline that performs parsing, namespace construction, and name resolution.

## The 6-Pass Pipeline

```mermaid
flowchart TB
    subgraph env_build["Env::build() — 6 passes"]
        direction TB
        P1["Pass 1: Walk Directory<br/>walkdir → lex → parse"]
        P2["Pass 2: Register Builtins<br/>Inject DEVICE_TYPES into every module"]
        P3["Pass 3: Declare<br/>Register names (no bodies yet)"]
        P4["Pass 4: Resolve Imports<br/>Wire import → ModuleId"]
        P5["Pass 5: Define<br/>Resolve types, store ProcDef/CompDef"]
        P6["Pass 6: Resolve<br/>RibStack-based name → BindId"]

        P1 --> P2 --> P3 --> P4 --> P5 --> P6
    end

    subgraph outputs["Outputs"]
        env["Env&lt;'prog&gt; — module tree + store"]
        diags["Vec&lt;Diagnostic&gt; — errors"]
    end

    P6 --> env
    P1 -.->|"parse errors"| diags
    P4 -.->|"import errors"| diags
    P6 -.->|"resolution errors"| diags

    style env fill:#4a6fa5,color:#fff
```

### Pass 1: Walk Directory
Uses `walkdir` to discover all `.rail` files. Each file is lexed and parsed via chumsky combinators into a [[AST|Program<'bump>]].

### Pass 2: Register Builtins
Every module's type namespace is injected with `DEVICE_TYPES` — the 11 built-in device types from [[NameResolution#Built-in Device Types]].

### Pass 3: Declare
Walks each module's items, registering names (composites, procs, routes, automations, binding names) in [[Semantic/Namespace]] instances. No bodies are stored yet.

### Pass 4: Resolve Imports
Wires `import` declarations to their target `ModuleId` via [[NameResolution#Import Resolution]].

### Pass 5: Define
Resolves type annotations, stores full `ProcDef`/`CompDef` definitions in [[DefStore]].

### Pass 6: Resolve
[[Semantic/RibStack]]-based name resolution for all expression bodies. Maps each `NodeId` to its resolved `BindId` in `module.binds`.

## Env Output

```rust
pub struct Env<'prog> {
    pub modules: IdVec<ModuleKind<'prog>>,
    pub root_id: Id<ModuleKind<'prog>>,
    pub store: DefStore<'prog>,
    pub arena: &'prog Bump,
}
```

## Namespace

```rust
pub struct Namespace<'prog> {
    pub types:     IdMap<..., Id<CompOrDevice>>,
    pub procs:     IdMap<Spur, Id<ProcDef>>,
    pub imports:   IdMap<Spur, ModuleId>,
}
```

Each module has its own namespace — there is no global namespace. Cross-module references go through imports. See [[Semantic/Namespace]].

## Import Resolution

Imports are path-based (`import my_module` or `import parent.child`). Resolution walks `ModuleId` hierarchy. Circular imports are detected and rejected.

**Note:** `ImportKind::Selected` is only enforced for proc imports — type-name resolution treats `Selected` identically to `Wildcard`. See [[KnownIssues]].

## RibStack

**File:** `loco-core/src/semantic/check/rib.rs`

Scope management — establishes a new rib at each block boundary. Resolves names by walking the stack from top (innermost scope) to bottom. See [[Semantic/RibStack]].

## Built-in Device Types

Defined in `loco-core/src/semantic/env/builtins.rs` (the `DEVICE_TYPES` slice):

| Name | Fields | Methods | Pin Kind |
|---|---|---|---|
| `turnout` | `pin: Pin` | `throw`, `close`, `is_closed`, `is_thrown` | `DigitalOut` |
| `signal` | `pin: Pin` | `red`, `green`, `amber`, `is_red`, `is_green`, `is_amber` | `DigitalOut` |
| `sensor` | `pin: Pin` | `wait`, `is_active` | `DigitalIn` |
| `loco` | `addr: Int` | `forward`, `reverse`, `stop`, `set_speed`, `function_on`, `function_off` | none |
| `roster` | (none) | (none) | none |

Additional types not exposed as built-in type names: `PinTurnout`, `DccTurnout`, `ServoTurnout`, `VirtualTurnout`, `DccSignal`, `ServoSignal`, `ImplicitLoco`.

## Prelude

Injected as a synthetic module. Currently defined programmatically in `builtins.rs` ([[KnownIssues|stdlib.rs is dead code]]). The `register_builtins()` function injects 5 device types (`turnout`, `signal`, `sensor`, `loco`, `roster`) plus an implicit unnamed `loco` device type into every module's type namespace. Additional `DeviceKind` variants (`PinTurnout`, `DccTurnout`, `ServoTurnout`, `VirtualTurnout`, `DccSignal`, `ServoSignal`, `ImplicitLoco`) exist in the enum but are never produced by `register_builtins`.

## Import Resolution — Known Gaps

- **Selected imports not enforced for types:** `ImportKind::Selected` is respected for proc imports but NOT for type imports — `lookup_type_path` treats `Selected` and `Wildcard` identically. Importing `foo::{SomeType}` still exposes every type name from `foo`. See [[KnownIssues]].
- **Qualified type paths unimplemented:** `lookup_type_path`'s multi-segment branch is a stub — `other_module::SomeComposite` always fails. See [[KnownIssues]].
- **`Visibility::Private` not enforced:** Wildcard imports and qualified paths both bypass privacy checks. See [[KnownIssues]].

# Namespace

**File:** `loco-core/src/semantic/check/namespace.rs`

The `Namespace` is a per-module registry for names in the [[RailLanguage#Three Namespaces|three namespaces]].

## Structure

```mermaid
classDiagram
    class Namespace {
        types: IdMap~(TypeName, Id~CompOrDevice~)~
        procs: IdMap~(Spur, Id~ProcDef~)~
        imports: IdMap~(Spur, ModuleId)~
    }

    class ImportKind {
        Wildcard
        Selected(Vec~Spur~)
    }

    class Visibility {
        Public
        Private (not enforced)
    }

    class NamespaceKind {
        Type
        Value
        State (aspirational — not implemented)
    }

    Namespace --> ImportKind
    Namespace --> Visibility
    Namespace --> NamespaceKind
```

```rust
pub struct Namespace<'prog> {
    pub types:   IdMap<TypeName<'prog>, Id<CompOrDevice>>,
    pub procs:   IdMap<Spur,           Id<ProcDef>>,
    pub imports: IdMap<Spur,           ModuleId>,
}
```

### Types Namespace

Maps type names to either a composite (`Id<CompDef>`) or a device (`Id<DeviceDef>`) via the `CompOrDevice` enum. Contains:
- Built-in device types (turnout, signal, sensor, loco, roster) — injected by [[NameResolution#Built-in Device Types|register_builtins()]]
- User-declared composite types
- Built-in primitive types (Int, Bool, Float, String) — injected via `with_builtins()`

### Procs Namespace

Maps procedure names to their `Id<ProcDef>`. Contains:
- User-declared procedures
- Routes and automations
- **Not** device methods — those live on [[TypeSystem#DeviceDef|DeviceDef.methods]]

### Imports Namespace

Maps simple names to the `ModuleId` they resolve to. Each entry is an imported module's visible API.

## ImportKind

```rust
pub enum ImportKind<'prog> {
    Wildcard,                           // import foo::bar::*
    Selected(&'prog [ast::Ident<'prog>]),  // import foo::{A, B}
}
```

## Key Operations

```rust
// Type namespace
fn insert_type(&mut self, name: Spur, ty: Ty)
fn lookup_type(&self, name: Spur) -> Option<Ty>
fn lookup_type_path(&self, path: &PathIdent, modules, root_id) -> Option<Ty>

// Proc namespace
fn insert_proc(&mut self, name: Spur, id: Id<ProcDef>, visibility: Visibility)
fn lookup_proc(&self, name: Spur) -> Option<&Id<ProcDef>>
fn lookup_proc_visibility(&self, name: Spur) -> Option<Visibility>

// Imports
fn insert_import(&mut self, target_id: ModuleId, kind: ImportKind)
fn resolve_proc(&self, path, modules, root_id) -> Option<Id<ProcDef>>
fn resolve_type_path(&self, path, modules, root_id) -> Option<Ty>
```

## Visibility

```rust
pub enum Visibility {
    Public,
    Private,
}
```

Only `pub` procs are visible to importing modules. Composites and let bindings are always public.

## Initialization

```rust
impl Namespace {
    pub fn new() -> Self
    pub fn with_builtins() -> Self  // Injects Int, Bool, Float, String
}
```

The `with_builtins()` constructor injects the four primitive types (but not device types — those are registered later by `register_builtins()`).

### Known Gap: Selected Imports for Types

`lookup_type_path` treats `ImportKind::Selected` identically to `ImportKind::Wildcard` — the selection list is ignored for type resolution. Only proc resolution (`resolve_proc`) respects the selection list. See [[KnownIssues]].

### Known Gap: Qualified Type Paths

`lookup_type_path` has no multi-segment branch — `other_module::SomeComposite` in a type annotation always returns `None`. See [[KnownIssues]].

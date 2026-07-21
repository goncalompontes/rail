# Module Tree

**File:** `loco-core/src/semantic/check/module_tree.rs`

The module tree represents the discovered and parsed Rail source files organized by directory hierarchy.

## ModuleKind

```mermaid
classDiagram
    class Env {
        modules: IdVec~ModuleKind~
        root_id: Id~ModuleKind~
        store: DefStore
        arena: &amp;Bump
    }

    class ModuleKind {
        File(FileModule)
        Folder(FolderModule)
    }

    class FileModule {
        namespace: Namespace
        items: Vec~ProgramItem~
        source: SourceKind
    }

    class FolderModule {
        namespace: Namespace
        children: IdVec~ModuleKind~
    }

    class Namespace {
        types: IdMap
        procs: IdMap
        imports: IdMap
    }

    Env --> ModuleKind
    ModuleKind --> FileModule
    ModuleKind --> FolderModule
    FolderModule --> ModuleKind: children
    FileModule --> Namespace
    FolderModule --> Namespace
```

```rust
pub enum ModuleKind<'prog> {
    File(FileModule<'prog>),
    Folder(FolderModule<'prog>),
}
```

Each node in the module tree is either a parsed file or a directory containing children.

## ModuleId

```rust
pub type ModuleId<'prog> = Id<ModuleKind<'prog>>;
```

A typed handle into the `IdVec<ModuleKind>` stored in [[NameResolution#Env Output|Env.modules]].

## FileModule

```rust
pub struct FileModule<'prog> {
    pub program: &'prog Program<'prog>,    // Parsed AST
    pub namespace: Namespace<'prog>,        // Per-module name registry
    pub rel_path: PathBuf,                  // Relative path from source root
    pub binds: HashMap<NodeId, BindId>,     // NodeId → binding resolution map
    pub proc_refs: HashMap<NodeId, Id<ProcDef>>, // NodeId → proc reference map
    pub startup_proc: Option<Id<ProcDef>>,  // Startup proc ID (if any)
}
```

## FolderModule

```rust
pub struct FolderModule<'prog> {
    pub children: HashMap<Spur, ModuleId<'prog>>,  // Named children
}
```

Folders exist only as organizational nodes in the module tree. They contain no code themselves.

## Tree Construction

Built during [[Semantic/NameResolution#Pass 1: Walk Directory|Env::build() Pass 1]]:

1. `walkdir` discovers all `.rail` files recursively
2. Each file is parsed into a `Program`
3. Directory hierarchy maps to `FolderModule` nodes
4. Files become `FileModule` nodes with empty `Namespaces`
5. Each file is parsed via chumsky combinators in `parse_program()`

## Known Gap: Folder Imports

Importing a folder module (e.g., `import sub` where `sub/` is a directory) resolves successfully during import resolution but qualified proc lookups (`sub::helper::bar()`) silently skip folder imports — `resolve_proc` filters them with `let ModuleKind::File(imported) = ... else { continue; }`. See [[KnownIssues]].

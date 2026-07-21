# Memory Management

The Rail compiler uses two distinct memory management strategies for different stages of the pipeline.

```mermaid
flowchart TB
    subgraph Arena["Arena (bumpalo::Bump)"]
        ast["AST nodes: &amp;'bump T<br/>Immutable after parsing<br/>All freed at once on drop"]
    end

    subgraph IdPools["Typed ID Pools"]
        defstore["DefStore — IdVec per kind<br/>(proc + comp + bind + device)"]
        block_pools["HirBlock.exprs — IdVec per block<br/>Id&lt;HirExpr&gt; only valid within block"]
        module_tree["Env.modules — IdVec&lt;ModuleKind&gt;<br/>tree of File/Folder modules"]
    end

    subgraph two_phase["Two-Phase Construction"]
        step1["1. allocate() — reserve slot"]
        step2["2. assign() — write into slot"]
        fwd_ref["Enables forward references"]
        step1 --> step2 --> fwd_ref
    end

    subgraph cross_ref["Cross-Reference Safety"]
        tcsnap["AST NodeId → TcSnapshot side table"]
        id_types["Distinct Id&lt;T&gt; prevents cross-pool confusion"]
        block_scope["Pool-scoped Id&lt;HirExpr&gt; prevents cross-block aliasing"]
    end

    Arena --> tcsnap
    IdPools --> two_phase
    two_phase --> id_types
    block_pools --> block_scope
```

## Arena Allocation (AST)

**Used by:** [[ParserCombinators]], [[AST]]

The entire AST is bump-allocated via `bumpalo::Bump`:

```rust
let arena = Bump::new();
Session::new().compile(source_dir, hw_config, &arena)?;
```

### How It Works

- A single `Bump` arena is created at the start of [[Pipeline|Session::compile()]]
- Every AST node (`Expr`, `Stmt`, `Block`, `ProcDef`, etc.) is allocated with `arena.alloc(value)`
- Allocation is O(1) — just bump a pointer
- No individual `free` calls — the entire arena is dropped when `compile()` returns
- The arena is threaded through as `&'prog Bump` via `ParseState`

### Lifetime

The `'prog` lifetime begins at `compile()` entry and ends when `CompileOutput` is dropped. All AST references borrow from this arena.

### Why Arena Allocation?

| Reason | Detail |
|---|---|
| Simplicity | No need to track individual lifetimes of thousands of AST nodes |
| Performance | Single-pointer allocation is faster than `Box`/`Vec` for large trees |
| Cache locality | Contiguous allocation order improves cache behavior |
| Pattern match | Rust's borrow checker works naturally with `&'prog [T]` slices |

## Typed Numeric ID Pools (HIR + Stores)

**Used by:** [[HirBuilder]], [[DefStore]], [[Optimizer]], [[Codegen/Lowering]]

After the AST is consumed, the HIR and semantic stores use [[IdSystem|Id<T>, IdVec<T>, IdMap<T>]].

### Two-Phase Construction

```rust
let mut vec = IdVec::new();
let id = vec.allocate();        // Phase 1: reserve slot
vec.assign(id, value);          // Phase 2: fill slot

let val = &vec[id];             // Index by typed ID
```

- **Phase 1 (`allocate`):** Reserves a slot, returns an `Id<T>` handle. No value is stored yet (the slot is logically pending).
- **Phase 2 (`assign`):** Stores the value in the reserved slot. Debug mode checks for double-assignment.
- **Access (`vec[id]`):** Indexing is O(1). Panics on unassigned slots.

### Why Two-Phase?

Enables **forward references**: during [[NameResolution]], a procedure can be referenced by `Id<ProcDef>` before its full definition is built. Pass 3 (declare) allocates IDs; Pass 5 (define) fills in the bodies.

### Per-Block Expression Pools

Each [[HirBuilder#HirProgram|HirBlock]] owns its own `IdVec<HirExpr>`:

```rust
pub struct HirBlock<'prog> {
    pub exprs: IdVec<HirExpr<'prog>>,  // Block-scoped expression pool
    pub stmts: Vec<HirStmt<'prog>>,
    pub terminator: HirTerminator<'prog>,
}
```

`Id<HirExpr>` values are only valid within their owning block. The `for_children`/`for_children_mut` helpers handle traversal with a known gap: `for_children_mut` lacks a `Block` arm (3 of 4 callers compensate with their own explicit `Block` handling; `allocate.rs`'s `walk_init_body` does not, so nested device `MakeComposite` nodes inside block-form `if`/block expressions are never visited for pin allocation).

## Comparison

| Aspect | Arena (AST) | ID Pools (HIR/Store) |
|---|---|---|
| Allocation | `&'bump T` reference | `Id<T>` handle |
| Ownership | Borrowed from arena | Index into `Vec<Option<T>>` |
| Deallocation | All at once (arena drop) | Per-pool (Vec drop) |
| Forward refs | N/A (arena is append-only) | Yes (two-phase allocate/assign) |
| Cross-references | Direct pointers | Typed IDs |
| Scope | Entire `'prog` lifetime | Per-pool (e.g., per-block for HirExpr) |

## String Interning

**Used by:** [[StringInterner]]

All identifiers, type names, and string literals are interned via `lasso::ThreadedRodeo`:

```rust
let spur: Spur = interner::intern("turnout");
let resolved: &str = interner::resolve(spur);
```

- `Spur` is a `u32` handle (8 bytes)
- Comparison is O(1) integer comparison
- Memory is deduplicated — each string stored once

## Stack Scoping (RibStack)

**Used by:** [[NameResolution]], [[Semantic/RibStack]]

Scope stacks use `Vec<Rib<T>>` — no allocation per variable, just `HashMap<Spur, T>` per scope level. Pushed/popped as blocks are entered/exited.

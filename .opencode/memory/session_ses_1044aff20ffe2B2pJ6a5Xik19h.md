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
Research how rustc handles definition IDs after name resolution. I need to understand rustc's approach to:

1. **DefId** — How does rustc identify definitions across crates? What's the structure (krate + index)? How does it differ from HirId?

2. **HirId** — What is rustc's HIR-level ID? How does it relate to DefId? Is it just a local index? How does it handle nested items?

3. **LocalDefId** — What is this and how does it relate to DefId?

4. **NodeId** — How does rustc use NodeId (from parsing) vs DefId (after resolution)? When does the transition happen?

5. **BodyId** — How does rustc identify function bodies separately from their definitions?

6. **ItemId / ImplId** — Are there specialized IDs for specific kinds of definitions?

Focus on the practical structure — what the enum/struct fields look like, how they're used in maps, and how they flow from resolution through HIR to MIR/LLVM.

Search the web for rustc source documentation and blog posts about DefId/HirId architecture.

---

ASSISTANT:
## Research: rustc Definition IDs After Name Resolution

### 1. DefId — Cross-crate Definition Identity

**What it is**: A `DefId` identifies a *named definition* (function, struct, enum, trait, impl, const, type alias, module) anywhere in the crate graph. It spans the entire compiler pipeline from parsing through MIR to codegen.

**Structure** (`rustc_span::def_id`):

```rust
#[repr(C)]
pub struct DefId {
    pub index: DefIndex,  // index into the def table for the crate
    pub krate: CrateNum, // which crate the definition lives in
}
```

- `CrateNum` identifies the crate (`LOCAL_CRATE` for the crate being compiled)
- `DefIndex` is an opaque `u32` index, essentially an interned shorthand for a `DefPath`
- On 64-bit little-endian, the whole struct hashes as a single `u64`
- On big-endian 64-bit, the field order is swapped to keep `DefIndex` in the low bits

**Key properties**:
- **Cross-crate**: survives into `.rlib` metadata. Other crates reference your definitions by `DefId`
- **Stable across compilations within a session**: `DefIndex` values are deterministic for the same source
- **Only definitions, not expressions**: no `DefId` for `42` or `x + y`
- **Survives past HIR**: used through MIR and LLVM codegen

**DefPath lookup**: Each `DefId` resolves to a `DefPath` (tree of parent-child relationships) via `DefPathTable`:

```rust
pub struct DefPathTable {
    index_to_key: IndexVec<DefIndex, DefKey>,
    def_path_hashes: IndexVec<DefIndex, Hash64>,
    def_path_hash_to_index: DefPathHashMap,
}
```

**DefKey** stores the parent `DefIndex` + `DisambiguatedDefPathData`, enabling reconstruction of the full path from crate root.

Sources:
- https://doc.rust-lang.org/nightly/nightly-rustc/rustc_hir/def_id/struct.DefId.html
- https://doc.rust-lang.org/beta/nightly-rustc/src/rustc_span/def_id.rs.html
- https://rustc-dev-guide.rust-lang.org/hir.html

---

### 2. LocalDefId — Statically-Local DefId

**What it is**: A `DefId` known to be in the current crate. Removes the `krate` field at the type level.

**Structure** (`rustc_span::def_id`):

```rust
pub struct LocalDefId {
    pub local_def_index: DefIndex,
}
```

**Usage**:
- `LocalDefId::to_def_id()` prepends `LOCAL_CRATE`
- `DefId::as_local()` checks `krate == LOCAL_CRATE` and returns `Option<LocalDefId>`
- Many `TyCtxt` queries take `LocalDefId` because they only operate on local HIR

**Conversion methods on `DefId`**:
```rust
impl DefId {
    pub fn is_local(self) -> bool;
    pub fn as_local(self) -> Option<LocalDefId>;
    pub fn expect_local(self) -> LocalDefId; // panics if not local
}
```

**Why it exists**: Prevents bugs where a non-local `DefId` is accidentally passed to a local-only operation. The type system enforces the invariant at compile time.

Sources:
- https://doc.rust-lang.org/nightly/nightly-rustc/rustc_hir/def_id/struct.LocalDefId.html
- https://github.com/rust-lang/rust/blob/master/compiler/rustc_span/src/def_id.rs

---

### 3. HirId — Fine-grained Local HIR Node Identity

**What it is**: Identifies *any* HIR node in the current crate — definitions *and* expressions, patterns, blocks, match arms, etc. Does not survive past HIR.

**Structure** (`rustc_hir_id`):

```rust
pub struct HirId {
    pub owner: OwnerId,      // LocalDefId of the enclosing item-like
    pub local_id: ItemLocalId, // unique within the owner
}

pub struct OwnerId {
    pub def_id: LocalDefId,
}
```

- `OwnerId` wraps `LocalDefId` — it's the definition of the enclosing `Item`, `TraitItem`, or `ImplItem`
- `ItemLocalId` is a dense `u32` index starting at 0 within each owner

**Two-level design reasoning**:
- `ItemLocalId`s within an owner occupy a *dense range* starting at zero
- This means per-owner maps can be `Vec<ItemLocalId, T>` instead of hash maps
- Moving an item within the source doesn't change its `local_id` — only the `owner` changes
- **Critical for incremental compilation**: stable hash keys are `(DefPathHash, ItemLocalId)`

**ItemLocalId**:

```rust
pub struct ItemLocalId(u32);  // dense per-owner, 0..N
```

**Example**: For `fn foo() { let x = 42; }`, the `HirId` tree:
- `foo`'s owner: `OwnerId { def_id: LocalDefId { index: ... } }`
- `foo`'s body block: `HirId { owner: <foo's owner>, local_id: 1 }`
- `let x = 42`: `HirId { owner: <foo's owner>, local_id: 2 }`
- `42` expression: `HirId { owner: <foo's owner>, local_id: 3 }`

**Conversion from LocalDefId**:
```rust
let hir_id: HirId = tcx.local_def_id_to_hir_id(local_def_id);
// This gives you the HirId where local_id == 0 (the "owner" node itself)
```

Sources:
- https://doc.rust-lang.org/stable/nightly-rustc/src/rustc_hir_id/lib.rs.html
- https://rustc-dev-guide.rust-lang.org/hir.html
- https://www.mehdi.cz/blog/rustc-defid-vs-hirid

---

### 4. NodeId — The AST Predecessor

**What it is**: Identifies every AST node during parsing and expansion. Serves as the bridge between AST and HIR.

**Structure** (`rustc_ast::node_id`):

```rust
pub struct NodeId(u32);
pub const CRATE_NODE_ID: NodeId = NodeId(0);
pub const DUMMY_NODE_ID: NodeId = NodeId::MAX;
```

**Role in the pipeline**:
1. **Parsing**: Every AST node gets a `NodeId`. Initially some are `DUMMY_NODE_ID`, then renumbered during expansion.
2. **Def collection** (`DefCollector` in `rustc_resolve::def_collector`): Walks the AST and calls `create_def(node_id, name, def_kind, span)` → produces a `LocalDefId` for each definition. The mapping `NodeId → LocalDefId` is stored.
3. **Resolution**: Name resolution produces `NodeMap<PartialRes>` maps — mapping AST node IDs to resolved definitions.
4. **Lowering (AST→HIR)**: `lower_node_id` converts `NodeId` into `HirId` within the current owner scope. Every `NodeId` that appears in HIR must be lowered. New HIR-only nodes (from desugaring) use `next_id()`.
5. **After HIR construction**: `NodeId` is mostly abandoned. The compiler operates on `HirId` and `DefId`.

**Resolver maps keyed by NodeId**:
```rust
pub(crate) partial_res_map: NodeMap<PartialRes>,
pub(crate) import_res_map: NodeMap<PerNS<Option<Res<NodeId>>>>,
pub(crate) label_res_map: NodeMap<NodeId>,
pub(crate) lifetimes_res_map: NodeMap<LifetimeRes>,
pub(crate) node_id_to_def_id: NodeMap<Feed<'tcx, LocalDefId>>,
```

**Transition timeline**:
```
Parsing → NodeId (universal)
  ↓
Def collection → NodeId → LocalDefId mapping created (for definitions)
  ↓
Name resolution → NodeMap<PartialRes> produced
  ↓
Lowering → NodeId → HirId mapping created. 
            Each owner gets a scope; lower_node_id / next_id produce HirIds.
  ↓
HIR analysis → HirId and DefId only. NodeId rarely accessed afterward.
```

Sources:
- https://doc.rust-lang.org/stable/nightly-rustc/src/rustc_ast/node_id.rs.html
- https://rustc-dev-guide.rust-lang.org/hir/lowering.html
- https://github.com/rust-lang/rust/blob/master/compiler/rustc_resolve/src/def_collector.rs

---

### 5. BodyId — Identifying Executable Bodies

**What it is**: Identifies a HIR `Body` (function body, const initializer, closure body, global asm). Wraps a `HirId` — the `HirId` of the body's root expression node.

**Structure** (`rustc_hir::hir`):

```rust
pub struct BodyId {
    pub hir_id: HirId,
}

pub struct Body<'hir> {
    pub params: &'hir [Param<'hir>],
    pub value: &'hir Expr<'hir>,  // the body's root expression
}
```

**API flow**:
```rust
// Given a LocalDefId (a function definition):
let body: &Body<'tcx> = tcx.hir_body_owned_by(def_id);

// Given a BodyId from a node:
let body: &Body<'tcx> = tcx.hir_body(body_id);

// Given a BodyId, find who owns it:
let owner: HirId = tcx.hir_body_owner(body_id);
let owner_def_id: LocalDefId = tcx.hir_body_owner_def_id(body_id);
```

**Stable hash**: `BodyId`'s stable hash key is `(DefPathHash, ItemLocalId)` — delegating to the underlying `HirId`.

**Body ownership**: Only certain `DefKind`s have bodies:
```rust
DefKind::Fn | DefKind::AssocFn → BodyOwnerKind::Fn
DefKind::Closure | DefKind::InlineConst → BodyOwnerKind::Closure
DefKind::Const { .. } | DefKind::AnonConst → BodyOwnerKind::Const { .. }
DefKind::Static { .. } → BodyOwnerKind::Static(mutability)
DefKind::GlobalAsm → BodyOwnerKind::GlobalAsm
```

Sources:
- https://doc.rust-lang.org/stable/nightly-rustc/rustc_hir/hir/struct.BodyId.html
- https://doc.rust-lang.org/stable/nightly-rustc/rustc_middle/hir/map/struct.Map.html
- https://rustc-dev-guide.rust-lang.org/hir.html

---

### 6. ItemId / ImplItemId / TraitItemId — Typed HIR Lookup Wrappers

**What they are**: Thin newtype wrappers around `OwnerId` for type-safe HIR map lookups. They exist so that `tcx.hir_item(id)`, `tcx.hir_impl_item(id)`, and `tcx.hir_trait_item(id)` have distinct parameter types.

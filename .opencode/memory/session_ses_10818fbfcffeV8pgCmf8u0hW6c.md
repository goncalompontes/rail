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
Implement Step 3 of Phase 2 of the rail compiler: Define HIR (High-Level Intermediate Representation) types.

## Context

Rail compiler at `rail-core/src/`. The semantic module is at `rail-core/src/semantic/`. Currently:
- `mod.rs` has `pub mod resolution; pub mod session; pub mod type_check;` — needs `pub mod hir;` added.
- No `hir.rs` file exists yet — you need to CREATE it.

**No git commits exist. Repo is fresh.** The codebase has no HIR or related code.

## Dependency info (from Cargo.toml)
- `slotmap = "1.1.1"` — provides `new_key_type!` macro
- `lasso = "0.7.3"` (with `multi-threaded`) — provides `Spur`
- `bumpalo = "3.20.3"` — not needed in HIR (HIR is owned)
- All deps already in Cargo.toml

## What to implement

### 1. Create `rail-core/src/semantic/hir.rs`

The HIR is an owned (no bumpalo references), flat data structure with all names resolved to `Spur` and all expressions annotated with inferred type indices.

```rust
//! High-Level Intermediate Representation (HIR).
//!
//! The HIR is produced by the type checker after name resolution and type
//! inference. It is an _owned_ (no arena references) data structure that
//! can outlive the compilation session.
//!
//! All names are resolved to `Spur` interned keys.
//! All expressions carry a `TyIdx` index into the type table.

use lasso::Spur;
use slotmap::new_key_type;

use crate::ast::{BinaryOp, Literal, UnaryOp};

// ── Key types ──────────────────────────────────────────────

new_key_type! {
    /// Key for a HIR node in the slotmap (currently unused but reserved).
    pub struct HirNodeId;
}

/// Index into the type table (Vec<Ty<'tcx>> produced by the type checker).
pub type TyIdx = usize;

/// Index into the expression arena (Vec<HirExpr>).
pub type HirExprId = usize;

// ── Program ────────────────────────────────────────────────

/// The top-level HIR program.
pub struct HirProgram {
    pub items: Vec<HirItem>,
}

/// A top-level HIR item.
pub enum HirItem {
    Proc(HirProcDef),
    Composite(HirCompositeDef),
    Binding(HirBindingDecl),
    Startup(HirBlock),
}

// ── Procedures ─────────────────────────────────────────────

pub struct HirProcDef {
    pub name: Spur,
    pub params: Vec<HirParam>,
    pub ret_ty: Option<TyIdx>,
    pub body: HirBlock,
}

pub struct HirParam {
    pub name: Spur,
    pub ty: TyIdx,
}

// ── Composites ─────────────────────────────────────────────

pub struct HirCompositeDef {
    pub name: Spur,
    pub fields: Vec<HirCompositeField>,
}

pub struct HirCompositeField {
    pub name: Spur,
    pub ty: TyIdx,
}

// ── Bindings ───────────────────────────────────────────────

pub struct HirBindingDecl {
    pub name: Spur,
    pub value: HirExprId,
}

// ── Blocks ─────────────────────────────────────────────────

pub struct HirBlock {
    pub stmts: Vec<HirStmt>,
}

pub enum HirStmt {
    Expr(HirExprId),
    Block(HirBlock),
    Binding {
        name: Spur,
        value: HirExprId,
    },
}

// ── Expressions ────────────────────────────────────────────

/// A single HIR expression, stored in the expression arena.
pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TyIdx,
}

pub enum HirExprKind {
    /// A literal value.
    Lit(Literal),
    /// A name reference.
    Path(Spur),
    /// An inline block expression.
    Block(HirBlock),
    /// Binary operation.
    Binary {
        op: BinaryOp,
        lhs: HirExprId,
        rhs: HirExprId,
    },
    /// Unary operation.
    Unary {
        op: UnaryOp,
        operand: HirExprId,
    },
    /// If-else conditional.
    If {
        cond: HirExprId,
        then: HirExprId,
        else_: Option<HirExprId>,
    },
    /// Function call.
    Call {
        callee: HirExprId,
        args: Vec<HirExprId>,
    },
    /// Field access on a composite.
    Field {
        receiver: HirExprId,
        name: Spur,
    },
    /// Grouped/parenthesized expression.
    Paren(HirExprId),
}
```

### 2. Modify `rail-core/src/semantic/mod.rs`

Add one line:
```rust
pub mod hir;
```

(Keep the existing three module declarations in alphabetical order — put `hir` between `resolution` and `session`.)

### Important notes

- Keep the HIR types minimal and focused. They are **owned data** with no lifetime parameters — `'static` except for Spur keys.
- `Literal`, `BinaryOp`, `UnaryOp` are from `crate::ast` — import them directly.
- The HIR uses `TyIdx = usize` instead of `Ty<'tcx>` to decouple from bumpalo lifetimes, so the HIR can outlive the arena.
- Add `#[allow(dead_code)]` on the module if cargo warns about unused types (they'll be used in later steps).
- Do NOT add `Default` derives or other unnecessary trait impls.
- Do NOT add Display/Debug derives beyond what's useful.

### Verify

```bash
cargo build -p rail-core 2>&1
```

The build should succeed with no errors or warnings.

Return the build output.

---

ASSISTANT:
I'll start by reading the files I need to understand and modify.

---

ASSISTANT:
Good. All types I need (`Literal`, `BinaryOp`, `UnaryOp`) are in `crate::ast`. Now I'll create the HIR file and modify `mod.rs`.

---

ASSISTANT:
Now let me build to verify:

---

ASSISTANT:
Build succeeds. No errors and no new warnings from the HIR module. The single existing warning (`check_expr` unused in `type_check.rs`) is pre-existing and unrelated.

---

ASSISTANT:
## Summary

**Files changed:**
- **Created** `rail-core/src/semantic/hir.rs` (161 lines) — all HIR type definitions
- **Modified** `rail-core/src/semantic/mod.rs` (+1 line) — added `pub mod hir;`

**HIR types defined:**
- `HirNodeId` — slotmap key (reserved for future use)
- `TyIdx`, `HirExprId` — index type aliases
- `HirProgram`, `HirItem` — top-level program structure
- `HirProcDef`, `HirParam` — procedure definitions
- `HirCompositeDef`, `HirCompositeField` — composite type definitions
- `HirBindingDecl` — binding declarations
- `HirBlock`, `HirStmt` — block/statement structure
- `HirExpr`, `HirExprKind` — expression representation with type annotations

All types are owned (no lifetime parameters, no bumpalo references). Names use `Spur` interner keys. Expressions carry `TyIdx` for inferred type indices. Build passes with no errors.
</conversation_update>

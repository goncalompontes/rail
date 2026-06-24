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
I need to implement Phase 2 of the rail compiler's semantic analysis module. The plan is already written and confirmed. I need to decompose Wave 1 into parallel execution tasks.

## Context

The project is a Rust compiler (rail-core library). The semantic module is at `rail-core/src/semantic/` with these files:
- `mod.rs` — just declares `pub mod resolution; pub mod session; pub mod type_check;`
- `session.rs` — Session::compile() orchestrates the pipeline. Currently has `CompileError { pub message: String }` (struct, not enum). CompileOutput has no HIR fields.
- `type_check.rs` — TypeChecker with String-based types. No TyKind, TypeInterner, or Ty aliases exist yet.
- `resolution.rs` — Has `ResolutionError { pub kind: ResolutionErrorKind }` struct and `ResolutionErrorKind` enum with variants: UnresolvedName, CircularImport, ModuleNotFound, ParseError, PrivateImport.

No git commits exist. No implementation has been done yet.

## Wave 1 (no dependencies between steps)

These three steps are independent and can run in parallel:

### Step 1 — TyKind, Ty, TypeInterner
**File**: `rail-core/src/semantic/type_check.rs`
Add before existing TypeError code:
- `pub type Ty<'tcx> = &'tcx TyKind<'tcx>;`
- `pub enum TyKind<'tcx> { Int, Float, Bool, String, Unit, Unknown, FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> }, Composite(Spur) }`
- `pub struct TypeInterner<'tcx> { arena: &'tcx Bump, types: HashMap<u64, Ty<'tcx>> }`
- `impl Display for TyKind` producing current string names (`"Int"`, `"Void"` for Unit, etc.)
- Methods: `new(arena)`, `intern(&mut self, kind) -> Ty`, `intern_slice(&mut self, kinds) -> &[Ty]`
- Verify: `cargo build -p rail-core` compiles

### Step 2 — CompileError enum + Display impls
**File**: `rail-core/src/semantic/session.rs`
Replace `pub struct CompileError { pub message: String }` with:
- `pub enum CompileError { Resolution(ResolutionError), TypeCheck(TypeError) }`
- Keep `impl fmt::Display for CompileError` that formats each variant
- Update Session::compile() to construct `CompileError::Resolution(...)` and `CompileError::TypeCheck(...)` variants
- Session::compile() currently has manual match-to-string for both ResolutionErrorKind and TypeErrorKind — these need to be replaced with Display usage
**File**: `rail-core/src/semantic/resolution.rs`
- Add `impl fmt::Display for ResolutionError` with text matching current format
**File**: `rail-core/src/semantic/type_check.rs`
- Add `impl fmt::Display for TypeError` (just the kind) with text matching current format
- Add `pub span: SimpleSpan` field to `TypeError` struct

Note: `SimpleSpan` is from chumsky. Import it:
```rust
use chumsky::span::SimpleSpan;
```
Or check what span type the parser uses.

### Step 3 — Define HIR types
**New file**: `rail-core/src/semantic/hir.rs`
Define owned HIR data structures:
- `HirNodeId` (slotmap key), `HirProgram { items: Vec<HirItem> }`
- `HirItem::Proc(HirProcDef) | Composite(HirCompositeDef) | Binding(HirBindingDecl) | Startup(HirBlock)`
- `HirProcDef { name: Spur, params: Vec<HirParam>, ret: Option<TyIdx>, body: HirBlock }`
- `HirParam { name: Spur, ty: TyIdx }`
- `HirCompositeDef { name: Spur, fields: Vec<HirCompositeField> }`, etc.
- `HirBlock { stmts: Vec<HirStmt> }`
- `HirStmt::Expr(HirExprId) | Block(HirBlock) | Binding{ name: Spur, value: HirExprId }`
- `HirExpr { kind: HirExprKind, ty: TyIdx }` — `HirExprId = usize`, `TyIdx = usize`
- `HirExprKind::Lit(Lit) | Binary { op, lhs, rhs } | Unary { op, operand } | ...`

## Your Task

Create a decomposition of these 3 steps into parallel workstreams. For each workstream specify:
1. The exact files to modify
2. The exact imports needed
3. The key types/functions to add or modify
4. Verification criteria

Account for these dependencies:
- `slotmap` crate may need to be added to Cargo.toml
- `bumpalo` is already a dependency
- `lasso::Spur` is used throughout
- `chumsky::span::SimpleSpan` — check if chumsky is already a dep
- Step 2 depends on TypeError and ResolutionError which exist but need Display impls and span field

Return a structured decomposition with all the details needed for a backend-coder to implement each workstream.

---

ASSISTANT:
Let me explore the current codebase state to verify dependencies and existing types before creating the decomposition.

---

ASSISTANT:
Let me also check the workspace-level Cargo.toml and confirm the internals of `chumsky::SimpleSpan`:

---

ASSISTANT:
Let me check the AST types that Step 3's HIR references (Lit, BinaryOp, etc.) and the internals of `ExprKind`:
</conversation_update>

</existing_memory>

<conversation_update>
ASSISTANT:
Now I have a comprehensive picture of the codebase. Let me produce the structured decomposition.

---

## Wave 1 — Parallel Execution Decomposition

### Pre-flight: Dependency Check

| Crate | In `Cargo.toml`? | Notes |
|-------|-------------------|-------|
| `bumpalo` | ✅ `3.20.3` with `collections` | Already a dep, used in TypeInterner |
| `chumsky` | ✅ `0.13.0` with `pratt`, `either` | Has `SimpleSpan` already used in resolution.rs |
| `slotmap` | ✅ `1.1.1` | Already a dep, used for HirNodeId |
| `lasso` | ✅ `0.7.3` with `multi-threaded` | `Spur` used throughout |
| `itertools` | ✅ `0.15.0` | Already used in session.rs |

No new crates need to be added to Cargo.toml.

---

### Track A — TyKind, Ty, TypeInterner

**Agent**: @backend-coder
**Files to modify**: `rail-core/src/semantic/type_check.rs`
**Files to read**: None beyond what's already shown — types are added at the top before the existing `TypeError` code.

#### Imports to add

```rust
use std::fmt;
use bumpalo::Bump;
```

(Existing imports `use std::collections::HashMap;` and `use lasso::Spur;` are already present.)

#### Types to define (add before line 17, before `use std::collections::HashMap` ... or better: add after the existing imports block, before `/// A simple type checker` comment on line 1... actually at the very top of the file after existing imports, around line 26):

```rust
// ── type system ────────────────────────────────────────────

/// An interned type handle — a reference-counted pointer into the type arena.
pub type Ty<'tcx> = &'tcx TyKind<'tcx>;

/// The kind of a type.
///
/// Int, Float, Bool, String, Unit, Unknown are the primitive types.
/// FnDef represents a function/procedure type with parameter types and a return type.
/// Composite represents a user-defined composite type identified by its Spur name.
#[derive(Debug, Clone)]
pub enum TyKind<'tcx> {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Unknown,
    FnDef {
        params: &'tcx [Ty<'tcx>],
        ret: Ty<'tcx>,
    },
    Composite(Spur),
}

/// A type interner that deduplicates types using a bump arena.
///
/// Types are arena-allocated and keyed by a hash of their structure,
/// ensuring that structurally identical types share the same `Ty` handle.
pub struct TypeInterner<'tcx> {
    arena: &'tcx Bump,
    types: HashMap<u64, Ty<'tcx>>,
}
```

#### Functions/impls to add

```rust
/// Hash a `TyKind` for interning purposes. Recursively hashes children.
fn hash_tykind(kind: &TyKind<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::mem::discriminant(kind).hash(&mut hasher);
    match kind {
        TyKind::Int
        | TyKind::Float
        | TyKind::Bool
        | TyKind::String
        | TyKind::Unit
        | TyKind::Unknown => {}
        TyKind::FnDef { params, ret } => {
            for param in *params {
                hash_tykind(param).hash(&mut hasher);
            }
            hash_tykind(ret).hash(&mut hasher);
        }
        TyKind::Composite(spur) => {
            spur.hash(&mut hasher);
        }
    }
    hasher.finish()
}

impl fmt::Display for TyKind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TyKind::Int => write!(f, "Int"),
            TyKind::Float => write!(f, "Float"),
            TyKind::Bool => write!(f, "Bool"),
            TyKind::String => write!(f, "String"),
            TyKind::Unit => write!(f, "Void"),
            TyKind::Unknown => write!(f, "Unknown"),
            TyKind::FnDef { params, ret } => {
                write!(f, "Fn(")?;
                for (i, param) in params.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{param}")?;
                }
                write!(f, ") -> {ret}")
            }
            TyKind::Composite(name) => {
                write!(f, "Composite({})", crate::interner::resolve(*name))
            }
        }
    }
}

impl<'tcx> TypeInterner<'tcx> {
    pub fn new(arena: &'tcx Bump) -> Self {
        TypeInterner {
            arena,
            types: HashMap::new(),
        }
    }

    /// Intern a `TyKind`, returning a shared `Ty` handle.
    /// Deduplicates: structurally equal kinds share the same handle.
    pub fn intern(&mut self, kind: TyKind<'tcx>) -> Ty<'tcx> {
        let hash = hash_tykind(&kind);
        if let Some(&ty) = self.types.get(&hash) {
            // Structural equality check to avoid hash collisions
            if ty == &kind {
                return ty;
            }
        }
        let ty: Ty<'tcx> = self.arena.alloc(kind);
        self.types.insert(hash, ty);
        ty
    }

    /// Intern a slice of `TyKind` values, returning `&[Ty]`.

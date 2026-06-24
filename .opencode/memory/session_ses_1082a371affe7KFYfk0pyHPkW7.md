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
Create a detailed implementation plan for Phase 2 of the Rail compiler. This phase refactors the type checker data structures to use rustc-like interned types, adds ariadne diagnostic support, and creates a new HIR (High-Level Intermediate Representation).

## Project Context

Rail is a Rust workspace (edition 2024) with `rail-core` (library) and `railc` (CLI stub).

### Current architecture
- `rail-core/src/semantic/type_check.rs` (~1131 lines) — type checker using **String** for all type representations
- `rail-core/src/semantic/session.rs` — orchestrator with `CompileError { message: String }`
- `rail-core/src/semantic/resolution.rs` — name resolution with `ResolutionError` enum
- `rail-core/src/semantic/mod.rs` — exports `resolution`, `session`, `type_check`

### Current type_check.rs design (needs refactoring)
- TypeChecker generates `String` from infer_expr, compares strings for type matching
- TypeChecker stores types in `decl_types: HashMap<NodeId, String>`
- TypeErrorKind uses `expected: String, found: String` for all variants
- No span tracking on TypeError
- check_expr exists but is unused

## Decisions from Phase 2 DISCUSS.md

D-01: **TyKind variants** — `Int`, `Float`, `Bool`, `String`, `Unit`, `Unknown`, `FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> }`, `Composite(Spur)`. Lifetime `'tcx`, derives Debug, Clone, PartialEq.
D-02: **Interning strategy** — Full rustc pattern: `TypeInterner` struct with dedup hashmap + `intern_ty(&mut self, kind: TyKind<'tcx>) -> Ty<'tcx>`. `type Ty<'tcx> = &'tcx TyKind<'tcx>` with pointer equality.
D-03: **CompileError refactor** — `enum CompileError { Resolution(ResolutionError), TypeCheck(TypeError) }` with `Display` impls on phase types. Eliminate `CompileError.message: String`.
D-04: **Scope** — 10 items:
1. TyKind enum
2. TypeInterner with dedup
3. TypeChecker rewrite — `String` → `Ty`
4. TypeErrorKind rewrite — `String` fields → `Ty`
5. CompileError enum
6. Display impls on phase errors (replaces match-to-string blocks in Session)
7. Ariadne diagnostic integration — spans on TypeError, `to_report()`
8. HIR creation — new IR with slotmap/indexmap IDs, all names resolved, types assigned
9. Pipeline wiring
10. Tests

## PLAN REQUIREMENTS

Plan should use the following wave structure:

### Wave 1: Foundation (no dependencies on other waves)

#### Step 1 — Define TyKind, Ty, TypeInterner (D-01, D-02)
Create in `rail-core/src/semantic/type_check.rs`:
```rust
pub type Ty<'tcx> = &'tcx TyKind<'tcx>;

#[derive(Debug, Clone, PartialEq)]
pub enum TyKind<'tcx> {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Unknown,
    FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> },
    Composite(Spur),
}

pub struct TypeInterner<'tcx> {
    arena: &'tcx Bump,
    types: HashMap<u64, Ty<'tcx>>, // hash → dedup
}

impl<'tcx> TypeInterner<'tcx> {
    pub fn new(arena: &'tcx Bump) -> Self;
    pub fn intern(&mut self, kind: TyKind<'tcx>) -> Ty<'tcx>;
    pub fn intern_slice(&mut self, kinds: &[TyKind<'tcx>]) -> &'tcx [Ty<'tcx>];
}
```

#### Step 2 — Define CompileError enum + Display impls (D-03)
In `rail-core/src/semantic/session.rs`:
```rust
pub enum CompileError {
    Resolution(ResolutionError),
    TypeCheck(TypeError),
}
```
Add `Display` impl for `ResolutionError` in `resolution.rs`.
Add `Display` impl for `TypeError` in `type_check.rs`.

#### Step 3 — Define HIR types (D-04 item 8)
New file: `rail-core/src/semantic/hir.rs`
Using slotmap or indexmap (already in dependencies: `indexmap` 2.14.0, `slotmap` 1.1.1):
- Define `HirNodeId` as slotmap key (e.g., `slotmap::new_key_type! { pub struct HirNodeId; }`)
- Define HIR types (HirExpr, HirStmt, HirProgram, etc.) with:
  - All names resolved (Spur references)
  - All types assigned (Ty references)
  - Spans for error reporting
  - Independent of bumpalo lifetimes (owned Vecs, slotmap keys)
- The HIR is produced by the type checker

### Wave 2: Type Checker Rewrite (depends on Wave 1)

#### Step 4 — Rewrite TypeChecker to use Ty instead of String (D-04 items 3-4)
- Replace `decl_types: HashMap<NodeId, String>` with `decl_types: HashMap<NodeId, Ty<'tcx>>`
- Rewrite `infer_expr()` to return `Result<Ty<'tcx>, ()>` using interner
- Rewrite all internal type comparisons to use Ty equality
- Update TypeErrorKind fields: `expected: String, found: String` → `expected: Ty<'tcx>, found: Ty<'tcx>`
- Add `span: SimpleSpan` back to TypeError (for ariadne)
- Add TypeInterner as a field of TypeChecker
- Remove `type_display_name()` — no longer needed since Ty has Display

#### Step 5 — Implement ariadne error reporting (D-04 item 7)
- Implement `TypeError::to_report(&self, source: &str) -> ariadne::Report`
- For each TypeErrorKind variant, produce appropriate ariadne Report with labels, notes, helps
- Wire into Session::compile()

#### Step 6 — Produce HIR from type checker (D-04 item 8)
- After type-checking each expression/proc, emit a corresponding HIR node
- TypeChecker gains `hir: Vec<HirNode>` or similar
- Session::compile() receives HIR output alongside CompileOutput

### Wave 3: Pipeline Integration (depends on Wave 2)

#### Step 7 — Wire everything through Session::compile() (D-04 item 9)
- Pass `&Bump` arena to TypeInterner
- Update error handling to use new CompileError enum
- Session produces HIR alongside CompileOutput

#### Step 8 — Register HIR module
- Add `pub mod hir;` to `rail-core/src/semantic/mod.rs`

### Wave 4: Tests (can run in parallel with Wave 2)

#### Step 9 — Update existing tests (D-04 item 10)
- All existing type checker tests need updating since TypeErrorKind fields changed from String to Ty
- Test helpers need TypeInterner setup

#### Step 10 — Add HIR tests
- Test HIR node construction
- Test that HIR preserves resolved names and assigned types

## Files to create/modify
- MODIFY: `rail-core/src/semantic/type_check.rs` — TyKind, TypeInterner, rewritten TypeChecker, TypeError with spans, ariadne reports, HIR production
- MODIFY: `rail-core/src/semantic/session.rs` — CompileError enum, pipeline integration
- MODIFY: `rail-core/src/semantic/resolution.rs` — Display impl for ResolutionError
- MODIFY: `rail-core/src/semantic/mod.rs` — register hir module
- CREATE: `rail-core/src/semantic/hir.rs` — HIR types with slotmap/indexmap

Output the complete PLAN.md. Do NOT ask questions — just produce the plan based on the evidence gathered.

---

ASSISTANT:
I'll start by reading the current source files to ground the plan in actual code structure, then produce the PLAN.md.

---

ASSISTANT:
Now let me check the Cargo.toml for available dependencies and the AST structure for reference:

---

ASSISTANT:
Let me read the AST module and check a few more structural details:

---

ASSISTANT:
Now let me check the existing planning state:

---

ASSISTANT:
Now I have complete context of the codebase. Let me produce the implementation plan.
</conversation_update>

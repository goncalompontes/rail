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
You are running a structured requirements discussion for Phase 2 of the Rail compiler project, which focuses on refactoring the type checker's data structures.

## Project Context

The Rail project is a Rust workspace (edition 2024) for a model railroad DSL compiler. It compiles Rail language source to EXRAIL for DCC-EX CommandStation.

## Current State (Phase 1 delivered)

The type checker at `rail-core/src/semantic/type_check.rs` currently uses **`String`** for all type representations. Key details:

```rust
// In TypeErrorKind — types are STRINGS:
TypeMismatch { expected: String, found: String }
ReturnTypeMismatch { proc_name: Spur, expected: String, found: String }
BinaryOpType { op: BinaryOp, lhs: String, rhs: String }
// ... etc for ALL error variants

// In TypeChecker — types inferred as Strings:
fn infer_expr(&mut self, expr: &Expr<'bump>) -> Result<String, ()>
fn check_expr(&mut self, expr: &Expr<'bump>, expected: &str) -> Result<(), ()>
fn type_display_name(&self, ty: &Type) -> String  // converts AST type path → display string

// In Session — CompileError is just a String:
pub struct CompileError { pub message: String }
```

What rustc does instead:
- `TyKind` enum with proper variants: `Bool`, `Int(IntTy)`, `Uint(UintTy)`, `Float(FloatTy)`, `Adt(DefId, Substs)`, `FnDef(DefId, Substs)`, etc.
- Types are interned through an arena: `Ty<'tcx>` is typically `&'tcx TyKind<'tcx>` or `Interned<'tcx, TyKind<'tcx>>`
- The type checker produces interned `Ty` handles, not Strings
- `CompileError` is a structured error typ

The user's two requirements:
1. **"approximate the current implementation to use data structures similar to the ones used by rustc"** — Replace String-based types with a proper interned `TyKind` enum
2. **"(MUST) update types to use a dedicated type instead of String"** — `CompileError.message: String` must become a proper type

## Preflight Evidence

- **Tech stack**: Rust edition 2024, bumpalo arena, lasso interner, chumsky parser
- **Prior decisions**: D-01 through D-04 from Phase 1 (type universe = Int/Float/Bool/String/Unit/Fn)
- **HasPriorDiscussions**: Yes (Phase 1 DISCUSS.md in .planning/phases/phase-1/)

## Discussion Topics (ask ONE question at a time)

Ask questions in this order, suppressing any already answered by evidence:

**1. TyKind design** — "What variants should the interned `TyKind` enum have?"
   - Evidence: Phase 1 D-01 says Int, Float, Bool, String, Unit, Function types. The current String-based values like "Int", "Bool", etc. map naturally to a TyKind enum.
   - The `Function` variant in a rustc-like design would need `params: &'tcx [Ty<'tcx>]` and `ret: Ty<'tcx>` (interned slices).

**2. Interning strategy** — "How should types be interned?"
   - Options:
     a. **bumpalo arena** (same arena as AST) — `&'bump TyKind<'bump>` — zero additional dependencies, consistent with existing pattern
     b. **slotmap / interned table** — similar to how rustc's `Interned` works, types get stable indices
     c. **lasso interner** — reuse existing Spur-based interning for types too
   - Evidence: The project already uses bumpalo for the AST and lasso for string interning. bumpalo is the simplest approach that's consistent with the existing codebase.

**3. CompileError refactor** — "What should the dedicated `CompileError` type look like?"
   - Currently: `pub struct CompileError { pub message: String }`
   - This carries errors from parsing, resolution, AND type checking
   - Options:
     a. Make `CompileError` an enum with variants for each phase: `Parse(ParseError)`, `Resolution(ResolutionError)`, `TypeCheck(TypeError)`
     b. Keep it simple with a message String but create a separate `TypeCheckError` that carries proper types (not Strings)
   - Evidence: `ResolutionError` and `TypeError` already exist as typed enums. The issue is that `Session::compile()` flattens them all into `CompileError { message: String }`.

**4. Scope** — "What's in vs out of scope for this phase?"
   - IN: Replace `String` with `TyKind` in `TypeErrorKind`, `TypeChecker`, and `CompileError`
   - OUT: Full rustc query system, trait system, borrow checking, or any new type checking features

### Question suppression rule

Skip a question if the answer is already clear from the evidence. If skipped, record it under "Suppressed Questions" with the evidence source.

Start the discussion now with your first question.

---

ASSISTANT:
Let me also check for prior DISCUSS.md and the Cargo.toml for context on existing dependencies.

---

ASSISTANT:
Good. I now have a thorough understanding of the codebase. Let me proceed with the discussion.

---

## Suppressed Questions

- **"What are the accepted acceptance criteria?"** → already defined in `.planning/phases/phase-2/FEATURE.md` as "Replace `String` with proper interned `TyKind` enum" and "Replace `CompileError.message: String` with a dedicated error type". No need to re-define.
- **"What is the current state of Phase 1?"** → `.planning/STATE.md` shows Phase 1 verified, all 11 steps complete.
- **"What dependencies exist in rail-core?"** → `Cargo.toml` shows bumpalo (arena), lasso (interner), chumsky (parser), slotmap, indexmap. bumpalo is the consistent pattern for arena allocation.

---

Question:
**What variants should the interned `TyKind` enum have?**

Here is what the current String-based type checker implicitly uses — every `to_string()` call and every `"..."` string literal in `type_check.rs`:

| String value | Used in | Meaning |
|---|---|---|
| `"Int"` | `infer_lit(Int)` | Integer literal type |
| `"Float"` | `infer_lit(Float)` | Float literal type |
| `"Bool"` | `infer_lit(Bool)`, if-condition, logical ops | Boolean type |
| `"String"` | `infer_lit(String)` | String literal type |
| `"Void"` | `infer_block` (empty/no-trailing-expr), no-else-if, no-ret-type | Unit/void type |
| `"Unknown"` | error recovery (name not in scope, unresolvable call) | Error recovery type |
| `"Proc"` | `infer_path(ResolvedDef::Proc)` | Callable procedure (placeholder) |
| `"Type"` | `infer_path(ResolvedDef::Composite/Builtin)` | Type used as expression (error) |

The `Proc` / `Type` are partial — they are not proper function types or type constructors but placeholders. The long-term design (per rustc) would use `FnDef(params, ret)` and `Composite(id)` variants.

Recommendation:
```rust
#[derive(Debug, Clone, PartialEq)]
pub enum TyKind<'tcx> {
    Int,
    Float,
    Bool,
    String,
    Unit,         // replaces "Void"
    Unknown,      // error recovery
    FnDef {
        params: &'tcx [Ty<'tcx>],
        ret: Ty<'tcx>,
    },
    Composite(Spur),  // user-defined composite type by name
}
```

Rationale:
- The six literals (`Int`, `Float`, `Bool`, `String`, `Unit`, `Unknown`) are direct 1:1 replacements of the current strings — zero semantic change to the type checker logic.
- `FnDef` with `&'tcx [Ty<'tcx>]` aligns with rustc's `TyKind::FnDef`. The params/ret are allocated in the same bump arena as the AST, which is already the project pattern (bumpalo + `&'bump` references).
- `Composite(Spur)` replaces the current "Type" placeholder by name, letting us carry the composite type name. This is simpler than rustc's `Adt(DefId, Substs)` approach, which would require a def-id table — unnecessary for this DSL's scope.
- `PartialEq` derived so existing equality comparisons like `body_ty == expected` keep working.
- The lifetime `'tcx` mirrors rustc's naming convention for the type context arena lifetime.

Alternatives:
- Keep `Void` instead of `Unit` — more consistent with the existing code but diverges from rustc convention.
- `Composite(NodeId)` instead of `Composite(Spur)` — ties to the AST node id rather than the name.
- Skip the `FnDef` variant entirely and keep `Proc` as a phantom — simplest change, but then function types remain unrepresentable.

Default if no response:
Proceed with the recommended `TyKind` enum as above (Int, Float, Bool, String, Unit, Unknown, FnDef, Composite(Spur)).
</conversation_update>

</existing_memory>

<conversation_update>
USER:
The user confirmed the TyKind enum design.

**Decision D-01:** TyKind variants — Int, Float, Bool, String, Unit, Unknown, FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> }, Composite(Spur). Lifetime `'tcx`, derives Debug, Clone, PartialEq.

Record this and proceed to the next question. The remaining topics are:

2. **Interning strategy** — "How should types be interned?" Options: (a) bumpalo arena (consistent with AST) — `&'bump TyKind<'bump>`; (b) slotmap/interned table; (c) lasso interner. The project already uses bumpalo everywhere, so (a) is the most consistent approach.

3. **CompileError refactor** — "What should the dedicated CompileError type look like?" Currently `CompileError { message: String }` flattens errors from parse/resolve/typecheck. Options: (a) Make it an enum with variants per phase; (b) Keep String for now but create TypedError that carries proper types.

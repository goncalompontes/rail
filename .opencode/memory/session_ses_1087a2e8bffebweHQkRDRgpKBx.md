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
Create a detailed implementation plan for adding **bidirectional type checking** to the Rail compiler.

## Project Context

Rail is a Rust workspace (edition 2024) with `rail-core` (library) and `railc` (CLI stub). The compiler pipeline currently: `lex → parse → name resolution (2-phase, rib stacks) → CompileOutput`. There is NO type checking yet.

## Existing Architecture (from .codebase/ARCHITECTURE.md)

### File layout
- `rail-core/src/ast.rs` — AST types (Expr, ExprKind, Literal, Type, Param, ProcDef, etc.)
- `rail-core/src/parser/` — lexer + parser (chumsky combinators)
- `rail-core/src/semantic/mod.rs` — module root for semantic passes
- `rail-core/src/semantic/resolution.rs` — name resolution (two-phase, rib stacks per namespace)
- `rail-core/src/semantic/session.rs` — Session::compile() orchestrator, calls Resolver::resolve()
- `rail-core/src/lib.rs` — public module declarations

### Key AST types (rail-core/src/ast.rs)
```rust
pub struct Type<'bump, S> { pub path: PathIdent<'bump, S>, pub id: NodeId }  // named type ref
pub struct Param<'bump, S> { pub name: Ident<S>, pub ty: Type<'bump, S>, pub span: S }
pub struct ProcDef<'bump, S> { pub name, pub params: &[Param], pub ret_ty: Option<Type>, pub body, ... }
pub struct Expr<'bump, S> { pub kind: &'bump ExprKind<'bump, S>, pub span: S, pub id: NodeId }
pub enum ExprKind<'bump, S> {
    Lit(Literal), Path(PathIdent), Block(&Block),
    Field{receiver, name}, Call{callee, args}, MethodCall{callee, method, args},
    Binary{lhs, rhs, op}, Unary{op, expr},
    If{cond, then, else_}, Paren(Expr),
}
pub enum Literal { Int(i64), Float(f64), Bool(bool), String(Spur) }
pub enum BinaryOp { Or, And, Eq, Ne, Lt, Gt, Le, Ge, Add, Sub }
pub enum UnaryOp { Not, Neg }
pub enum Stmt<'bump, S> { Expr(Expr), Block(&Block), Binding{name, value, span} }
pub enum BindingKind { Const(Expr), Init(InitExpr) }
pub struct CompositeField { pub name: Ident, pub ty: Type }
```

### Name resolution output
```rust
pub struct CompileOutput<'bump> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,  // name → definition mapping
}
```
Name resolution already resolves all names into `ResolvedDef` variants (Proc, Composite, Binding, Param, CompositeField, State, Builtin). The type checker receives this mapping.

### Session::compile() flow
```rust
fn compile(source_dir, arena) -> Result<CompileOutput, CompileError> {
    let program = parse_main(source_dir, arena)?;
    let mut resolver = Resolver::new();
    let (resolutions, modules, errors) = resolver.resolve(program, source_dir, arena);
    if !errors.is_empty() { return Err(...); }
    Ok(CompileOutput { program, modules, resolutions })
}
```

## Decisions from DISCUSS.md

D-01: **Type universe** — Int, Float, Bool, String, Unit + function types. No composites/generics.
D-02: **Scope** — Type-check all expression forms, validate proc return types against ret_ty, check param types at call sites. Let bindings infer type from initializer.
D-03: **Error strategy** — Typed internal error enum (matchable) + ariadne for rich diagnostics.
D-04: **Acceptance criteria** — Comprehensive success AND failure tests for all expression forms and annotation points across the AST.

### Out of scope (explicitly deferred)
- Generics / type polymorphism
- Composite types as type system citizens (CompositeDef validation deferred)
- Type classes / traits
- Subtyping / coercion
- Explicit type annotations on let bindings

## PLAN REQUIREMENTS

Create PLAN.md tasks tracing to D-XX decisions. Each task should reference which decision(s) it implements.

### Phase structure (suggested)

**Wave 1: Core types and scaffolding (no new module dependencies)**
1. Define `TypeKind` enum (D-01) — the type universe as an AST-like type representation
2. Define `TypeError` / `TypeErrorKind` enum (D-03) — typed errors matching TypeKind violations
3. Create `TypeChecker` struct in `rail-core/src/semantic/type_check.rs` (D-02)

**Wave 2: Type inference rules (builds on Wave 1)**
4. Implement `infer_expr()` for each ExprKind variant — returns TypeKind for each expression form
5. Implement `check_expr()` for bidirectional checking against expected types
6. Implement `check_proc_def()` — validates param types and return type
7. Implement `check_binding()` — let-binding type inference

**Wave 3: Integration and error reporting (builds on Wave 2)**
8. Wire type checking into Session::compile() pipeline (after resolution, before CompileOutput)
9. Implement ariadne error conversion from TypeErrorKind to ariadne::Report

**Wave 4: Tests (parallel with Waves 2-3)**
10. Write unit tests for all success scenarios (D-04)
11. Write unit tests for all failure/error scenarios (D-04)

### File dependency graph
```
new: rail-core/src/semantic/type_check.rs  (depends on: ast.rs, resolution.rs)
mod: rail-core/src/semantic/mod.rs         (exports type_check module)
mod: rail-core/src/semantic/session.rs     (calls type_check::type_check())
test: (in-module #[cfg(test)] in type_check.rs)
```

### Files to create/modify
- CREATE: `rail-core/src/semantic/type_check.rs` — all type checking logic
- MODIFY: `rail-core/src/semantic/mod.rs` — add `pub mod type_check;`
- MODIFY: `rail-core/src/semantic/session.rs` — add type checking step
- MODIFY: `rail-core/src/ast.rs` — possibly add a `TypeKind` enum (or put it in type_check.rs)
- TEST: in-module tests in type_check.rs

### What to include in each task
- File path and purpose
- Key types/functions to implement
- D-XX decision tracing
- Dependencies on other tasks
- Wave assignment

Output the complete PLAN.md. Do NOT ask questions — just produce the plan based on the evidence gathered.

---

ASSISTANT:
Let me verify the key files before writing the plan.

---

ASSISTANT:
Let me also check the error infrastructure and the full ResolvedDef enum plus the lib.rs.

---

ASSISTANT:
Let me check the architecture docs and existing test patterns.

---

ASSISTANT:
Let me verify NodeId and look at the parser's node ID generation pattern.

---

ASSISTANT:
Now I have comprehensive knowledge of the codebase. Let me produce the plan.
</conversation_update>

</existing_memory>

<conversation_update>
ASSISTANT:
Here is the detailed implementation plan.

---

# Plan: Bidirectional Type Checking for Rail

## Overview

Add a type-checking pass to the Rail compiler pipeline that validates all expression forms, verifies procedure signatures against their bodies, checks call-site argument types, and infers types for let-bindings. The type checker runs after name resolution (consuming the `resolutions` map) and before `CompileOutput` construction. It produces a typed error enum for structured diagnostics.

## Requirements

- D-01: Type universe = Int, Float, Bool, String, Unit + function types (`params → ret`)
- D-02: Type-check all `ExprKind` variants (`Lit`, `Path`, `Block`, `Call`, `MethodCall`, `Field`, `Binary`, `Unary`, `If`, `Paren`). Validate proc return types against `ret_ty`. Check param types at call sites. Let-bindings infer type from initializer.
- D-03: Typed `TypeErrorKind` enum (matchable) + ariadne `Report` conversion.
- D-04: Tests for all expression forms — both success and failure cases.

## Out of Scope (explicitly deferred per DISCUSS.md)

- Generics / type polymorphism
- Composite types as type system citizens (CompositeDef validation deferred)
- Type classes / traits
- Subtyping / coercion
- Explicit type annotations on let bindings

## Architecture Changes

- **New file**: `rail-core/src/semantic/type_check.rs` — `TypeKind`, `TypeError`/`TypeErrorKind`, `TypeChecker` struct, inference and checking functions, ariadne conversion, in-module tests.
- **Modified**: `rail-core/src/semantic/mod.rs` — add `pub mod type_check;`
- **Modified**: `rail-core/src/semantic/session.rs` — add type checking step after name resolution; extend `CompileError` to carry typed errors.
- **No changes to**: `ast.rs`, `resolution.rs`, `lib.rs`, `Cargo.toml` (ariadne already a dependency).

## File Dependency Graph

```
rail-core/src/semantic/type_check.rs
  ├── depends on: ast.rs (Expr, ExprKind, Literal, Type, Param, ProcDef, Block,
  │                     Stmt, BindingDecl, BindingKind, BinaryOp, UnaryOp,
  │                     Program, ProgramItem, CompositeDef, ActorDef, etc.)
  ├── depends on: resolution.rs (ResolvedDef, ModuleData)
  └── depends on: parser/mod.rs (NodeId)

rail-core/src/semantic/mod.rs
  └── exports: pub mod type_check;

rail-core/src/semantic/session.rs
  └── imports: super::type_check::TypeChecker
```

## Implementation Steps

---

### Wave 1 — Core types and scaffolding (no new module dependencies)

#### Step 1 — Define `TypeKind` enum

**File**: `rail-core/src/semantic/type_check.rs`

**Task**: Define the type universe as a `TypeKind` enum representing every type the type system knows about. This is the internal type representation — distinct from the AST `Type` node (which is a name reference).

```rust
/// The internal type representation for the Rail type system.
///
/// Builtin types (Int, Float, Bool, String, Unit) are distinguished from
/// function types which carry parameter types and a return type.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeKind {
    Int,
    Float,
    Bool,
    String,
    Unit,
    Function {
        params: Vec<TypeKind>,
        ret: Box<TypeKind>,

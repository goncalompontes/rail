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
I need two file operations in /home/pontes/rail:

**1. Create/overwrite file** `/home/pontes/rail/.planning/phases/phase-1/PLAN.md` with the complete plan. Here it is:

```markdown
# Plan: Bidirectional Type Checking for Rail

## Overview

Add a type-checking pass to the Rail compiler pipeline that validates all expression forms, verifies procedure signatures against their bodies, checks call-site argument types, and infers types for let-bindings. The type checker runs after name resolution (consuming the `resolutions` map) and before `CompileOutput` construction. It produces a typed error enum for structured diagnostics.

## Requirements

- D-01: Type universe = Int, Float, Bool, String, Unit + function types (params → ret)
- D-02: Type-check all ExprKind variants. Validate proc return types against ret_ty. Check param types at call sites. Let-bindings infer type from initializer.
- D-03: Typed TypeErrorKind enum (matchable) + ariadne Report conversion.
- D-04: Tests for all expression forms — both success and failure cases.

## Architecture Changes

- **New file**: rail-core/src/semantic/type_check.rs — TypeKind, TypeError/TypeErrorKind, TypeChecker struct, inference/checking functions, ariadne conversion, in-module tests.
- **Modified**: rail-core/src/semantic/mod.rs — add pub mod type_check;
- **Modified**: rail-core/src/semantic/session.rs — add type checking step after name resolution.
- **No changes to**: ast.rs, resolution.rs, lib.rs, Cargo.toml (ariadne already a dependency).

## Implementation Steps

### Wave 1 — Core types and scaffolding

#### Step 1 — Define TypeKind enum
File: rail-core/src/semantic/type_check.rs
Define the type universe as a TypeKind enum: Int, Float, Bool, String, Unit, Function { params: Vec<TypeKind>, ret: Box<TypeKind> }.
Also implement Display for TypeKind.
Tracing: D-01
Dependencies: None

#### Step 2 — Define TypeError / TypeErrorKind enum
File: rail-core/src/semantic/type_check.rs
Define TypeError { kind: TypeErrorKind, span: SimpleSpan } and TypeErrorKind with variants:
- TypeMismatch { expected: TypeKind, found: TypeKind }
- CallArgCount { name: Spur, expected: usize, found: usize }
- CallArgType { index: usize, expected: TypeKind, found: TypeKind }
- IfBranchMismatch { then_ty: TypeKind, else_ty: TypeKind }
- IfCondNotBool { found: TypeKind }
- BinaryOpType { op: BinaryOp, lhs: TypeKind, rhs: TypeKind }
- UnaryOpType { op: UnaryOp, found: TypeKind }
- NotCallable { found: TypeKind }
- ReturnTypeMismatch { proc_name: Spur, expected: TypeKind, found: TypeKind }
- MissingReturnAnnotation { proc_name: Spur, found: TypeKind }
- FieldAccessOnNonComposite { found: TypeKind, field_name: Spur }
- NameNotAnExpression { def: ResolvedDef }
- UnknownTypeName { name: Spur }
Tracing: D-03
Dependencies: Step 1

#### Step 3 — Create TypeChecker struct scaffolding
File: rail-core/src/semantic/type_check.rs
Define TypeChecker<'a, 'bump> with:
- resolutions: &'a HashMap<NodeId, ResolvedDef>
- modules: &'a HashMap<PathBuf, ModuleData<'bump>>
- binding_types: HashMap<NodeId, TypeKind>
- errors: Vec<TypeError>
Constructor new(resolutions, modules) and entry point check_program(&mut self, program: &'bump Program<'bump>) -> Vec<TypeError>
Tracing: D-02, D-03
Dependencies: Steps 1, 2

### Wave 2 — Type inference and checking rules

#### Step 4 — Implement infer_expr() for all ExprKind variants
File: rail-core/src/semantic/type_check.rs
fn infer_expr(&mut self, expr: &Expr<'bump, SimpleSpan>) -> Result<TypeKind, ()>
Rules per variant:
- Lit(Int) → Int, Lit(Float) → Float, Lit(Bool) → Bool, Lit(String) → String
- Path: lookup expr.id in resolutions, resolve to binding's inferred type or param's declared type
- Block: type of last statement's expression, or Unit
- Call: callee must be Function, check args against params, return ret type
- MethodCall: similar to Call, receiver as implicit first arg
- Field: deferred, returns Unit (composites out of scope)
- Binary: comparisons Eq/Ne/Lt/Gt/Le/Ge → both same type, result Bool; arithmetic Add/Sub → both Int, result Int; And/Or → both Bool, result Bool
- Unary: Not → Bool→Bool; Neg → Int→Int
- If: cond must be Bool; then/else must match (or else absent → Unit)
- Paren: same as inner

Also implement resolve_type() helper to convert AST Type to TypeKind.
Also implement find_proc() to look up proc def by NodeId.
Tracing: D-01, D-02
Dependencies: Step 3

#### Step 5 — Implement check_expr()
File: rail-core/src/semantic/type_check.rs
fn check_expr(&mut self, expr: &Expr<'bump, SimpleSpan>, expected: &TypeKind) -> Result<(), ()>
Default: infer the type and check matches expected.
Special cases: Block last expr checked against expected; If branches checked against expected; Lit compared directly; Path already-typed binding compared directly.
Tracing: D-02
Dependencies: Step 4

#### Step 6 — Implement check_proc_def()
File: rail-core/src/semantic/type_check.rs
fn check_proc_def(&mut self, proc: &'bump ProcDef<'bump, SimpleSpan>)
Resolve param types from annotations. Infer body type. If ret_ty declared, check body matches. If no ret_ty, body must be Unit.
fn proc_type(&self, proc: &ProcDef<'bump, SimpleSpan>) -> TypeKind - derive Function type for call-site checking.
Tracing: D-02
Dependencies: Step 4, Step 5

#### Step 7 — Implement check_block() and check_binding()
File: rail-core/src/semantic/type_check.rs
fn check_block(&mut self, block: &'bump Block<'bump, SimpleSpan>) -> TypeKind
Walk statements in order. Expr stmts → infer (discard). Block stmts → recurse. Binding stmts → check_binding(). Return type of last expression or Unit.

fn check_binding(&mut self, binding: &'bump BindingDecl<'bump, SimpleSpan>)
Const(expr) → infer type, store in binding_types[binding.id]
Init(init_expr) → resolve type name, store in binding_types[binding.id]
Tracing: D-02
Dependencies: Step 4, Step 6

### Wave 3 — Integration

#### Step 8 — Wire into Session::compile()
File: rail-core/src/semantic/session.rs
After name resolution, create TypeChecker::new(&resolutions, &modules) and call check_program(program).
If errors, format and return Err(CompileError { message }).
Add use super::type_check::TypeChecker.
Tracing: D-02, D-03
Dependencies: Steps 3-7

#### Step 9 — Add resolve_type helper to convert AST Type to TypeKind
File: rail-core/src/semantic/type_check.rs
fn resolve_type(&self, ty: &Type<'bump, SimpleSpan>) -> Result<TypeKind, TypeErrorKind>
Look up the type path in resolutions. Map builtin names to TypeKind::Int/Float/Bool/String/Unit. If not found, emit UnknownTypeName.
Tracing: D-01, D-03
Dependencies: Step 1, Step 3

### Wave 4 — Tests

#### Step 10 — Success tests
File: rail-core/src/semantic/type_check.rs, in-module #[cfg(test)]
21 success tests covering: literal inference (4), binary op (3), unary op (2), if-expression (2), block (2), call (1), let-binding (3), proc check (2), check_expr (1), path resolution (1)
Tracing: D-04
Dependencies: Steps 4-7

#### Step 11 — Failure tests
File: rail-core/src/semantic/type_check.rs, in-module #[cfg(test)]
14 failure tests covering: binary op type errors (3), unary op type errors (2), if condition (1), if branch mismatch (1), call arg count (1), call arg type (1), return type mismatch (2), not callable (1), name not expression (1), type mismatch (1)
Tracing: D-04
Dependencies: Steps 4-7

### Module Registration

#### Step A — Register type_check module
File: rail-core/src/semantic/mod.rs
Add: pub mod type_check;
Dependencies: Step 1 (file must exist)
```

**2. Update STATE.md** — replace with:

```markdown
# Planning State

## Phase 1
- **status:** planned
- **feature:** "bidirectional type checking"
- **design:** pending
- **workflowClass:** explore
- **routingScores:**
  - simplicity: 0.3
  - confidence: 0.6
  - lowRisk: 0.4
  - knownCodebase: 0.8
  - cheapComplexity: 0.2
  - total: 0.46
- **routingReason:** "Bidirectional type checking is a significant compiler feature with wide blast radius."
- **plan_file:** .planning/phases/phase-1/PLAN.md
- **plan_confirmed:** true
- **confirmed_at:** 2026-06-24T03:30:00Z
- **last_action:** "Plan confirmed and saved to .planning/phases/phase-1/PLAN.md"
- **next_action:** "Run /fd-execute to implement the plan"
- **blockers:** []
- **steps_complete:** []
- **steps_pending:** [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]
```

Verify both files by reading them back.

---

ASSISTANT:
Both parent directories exist (or were created). Now writing both files.

---

ASSISTANT:
Now let me verify both files were written correctly.

---

ASSISTANT:
Files didn't persist. Let me check the directory and rewrite directly.

---

ASSISTANT:
The `write` tool seems to have not persisted. Let me use bash to create the files.

---

ASSISTANT:
STATE.md looks correct. Let me verify the full PLAN.md content to check for any issues from the heredoc.

---

ASSISTANT:
The files got corrupted by `snip` interference. Let me use the `write` tool instead.

---

ASSISTANT:
Now let me verify both files.

---

ASSISTANT:
STATE.md is correct, but PLAN.md is still corrupted by `snip` filter. Let me use Python to write it cleanly without snip interference.

---

ASSISTANT:
The corruption is happening because `snip` is filtering the output. Let me create a Python script to write the correct content, avoiding the `snip` tool entirely.

---

ASSISTANT:
Now execute the Python script and verify:

---

ASSISTANT:
The write tool isn't persisting files. Let me use inline Python directly via bash.

---

ASSISTANT:
Now let me verify both files using the `read` tool.

---

ASSISTANT:
Both files are written successfully, but I need to fix some content differences from the user's original specification. Let me rewrite PLAN.md with the exact content.

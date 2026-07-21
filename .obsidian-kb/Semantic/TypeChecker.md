# Type Checker

**File:** `loco-core/src/semantic/check/typechecker.rs`

A pure **bottom-up synthesis (inference)** type checker. No unification variables, no top-down checking, no Hindley-Milner. Types flow from leaves upward.

```mermaid
sequenceDiagram
    participant Module as Module Tree
    participant TC as TypeChecker
    participant Ctx as ModuleCtx
    participant Inf as inference functions

    TC->>Module: for each module item
    TC->>Ctx: create ModuleCtx(module, snapshot)

    rect rgb(240,248,255)
        Note over Ctx,Inf: Bottom-up type synthesis
        Ctx->>Inf: infer_return_type(proc)
        Inf->>Inf: walk statements
        Inf->>Inf: infer_expression(expr)
        Inf->>Inf: infer_binary(lhs, rhs, op)
        Inf->>Inf: infer_call(callee, args)
        Inf->>Inf: infer_if_else(cond, then, else)
        Inf->>Inf: infer_init_expr(type, fields)
        Inf->>Inf: infer_method_call(receiver, method, args)
        Inf-->>Ctx: Ty
    end

    Ctx->>Ctx: store Ty in TcSnapshot
    Ctx->>Ctx: store ResolvedKind in TcSnapshot
    TC-->>TC: Vec~CompileError~

    Note over TC: Zero errors required before HirBuilder
```

## TypeChecker Struct

```rust
pub struct TypeChecker<'a, 'prog> {
    env: &'a mut Env<'prog>,
    snapshot: TcSnapshot,
    errors: Vec<CompileError>,
}
```

## TcSnapshot

```rust
pub struct TcSnapshot {
    pub nodes:  HashMap<NodeId, Ty>,
    pub resolved: HashMap<NodeId, ResolvedKind>,
}
```

Two parallel maps keyed by [[AST#NodeId|NodeId]]:
- `nodes`: the inferred [[TypeSystem|Ty]] for each expression
- `resolved`: what each name resolved to ([[DefStore]] handle)

## Inference Functions

| Function | Infers |
|---|---|
| `infer_expr` | Any expression (main dispatch) |
| `infer_literal` | Literal → Ty |
| `infer_path` | Name path → resolved type |
| `infer_binary` | Binary op → operand types + result type |
| `infer_unary` | Unary op → operand type + result type |
| `infer_call` | Function call → argument type checking |
| `infer_method_call` | Method dispatch on composite/device |
| `infer_if` | Condition must be bool, branches unify |
| `infer_block` | Block: check stmts, return tail |
| `infer_init_expr` | Init expression field type checking |

## Type Checking Rules

| Construct | Rule |
|---|---|
| `if` | Condition must be `Ty::Bool`; both branches must unify to same type |
| Binary `+`, `-`, `*`, `/` | Both operands must be same numeric type (`Int` or `Float`) |
| Binary `==`, `!=`, `<`, `>` etc. | Both operands must be same type; result is `Bool` |
| Logical `&&`, `\|\|` | Both operands must be `Bool` |
| Unary `!` | Operand must be `Bool` |
| Unary `-` | Operand must be numeric |
| Function call | Arg count and types must match proc signature |
| Method call | Must exist on type; arg count/types must match |
| Init expression | Field count and types must match type definition |
| Return type | Must match declared return type of enclosing proc |

## Error Handling

Errors are accumulated in `Vec<CompileError>` and returned at the end. If any error exists, [[HirBuilder]] is not invoked. See [[ErrorModel#CompileError]] for the full variant list (19 variants, but `TypeMismatch` and `BindingTypeAnnotationMismatch` are never constructed).

## Known Gaps

- **Condition composition:** `Condition` values cannot be combined with `and`/`or` (`infer_binary` requires `Bool`, not `Condition`). Rail condition methods like `is_red()` and `is_active()` can only be used bare in `if` position.
- **Device/Composite comparison:** Comparing two devices with `==` type-checks (both sides `Ty::Device`) but has no lowering — it will fail at codegen with `UnlowerableExpression`.

## ModuleCtx

**File:** `loco-core/src/semantic/check/ctx.rs`

Per-module type-check context:

```rust
pub struct ModuleCtx<'a, 'prog> {
    module: &'a ModuleKind<'prog>,
    store: &'a DefStore<'prog>,
    binds: &'a IdMap<BindId, BindDef>,
    snapshot: &'a mut TcSnapshot,
    namespace: &'a Namespace<'prog>,
}
```

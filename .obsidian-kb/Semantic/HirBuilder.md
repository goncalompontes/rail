# HIR Builder

**File:** `loco-core/src/semantic/check/builder.rs`

The `HirBuilder` transforms a type-checked module tree (`Env` + `TcSnapshot`) into `HirProgram`, the typed intermediate representation consumed by the [[Optimizer]] and [[Codegen/Lowering]].

```mermaid
flowchart LR
    subgraph Inputs["Inputs"]
        env["Env&lt;'prog&gt; — module tree + store"]
        ts["TcSnapshot — types + resolutions"]
    end

    subgraph Builder["HirBuilder"]
        direction TB
        program["HirProgram"]
        blocks["HirBlock per scope<br/>each with own IdVec~HirExpr~ pool"]
        terms["HirTerminator per block<br/>(Expr id or Unit)"]
    end

    subgraph Translations["Key Translations"]
        lit["Literal::Int(42) → Const(Value::Int(42))"]
        path["ExprKind::Path → BindRef { name, id }"]
        call["ExprKind::Call → Call { callee, args }"]
        devcall["device.method() → IntrinsicCall::*"]
        init["new Device { pin } → MakeComposite"]
    end

    env --> program
    ts --> program
    program --> blocks
    program --> terms
    Translations --> program

    style env fill:#6a9fb5,color:#fff
    style ts fill:#6a9fb5,color:#fff
    style program fill:#4a6fa5,color:#fff
```

## HirProgram

```rust
pub struct HirProgram<'prog> {
    pub store: DefStore<'prog>,
    pub proc_bodies: IdMap<ProcDef, HirProc<'prog>>,
    pub startup_proc: Option<HirProc<'prog>>,
    pub init_bodies: IdMap<BindDef, InitBody<'prog>>,
}
```

| Field | Description |
|---|---|
| `store` | Same [[DefStore]] from [[NameResolution]] |
| `proc_bodies` | Each [[TypeSystem#ProcDef|ProcDef]] maps to a typed `HirProc` |
| `startup_proc` | Optional startup sequence |
| `init_bodies` | Device/composite constructor expressions |

## Per-Block Expression Pools

Each `HirBlock` owns its own expression pool:

```rust
pub struct HirBlock<'prog> {
    pub exprs: IdVec<HirExpr<'prog>>,
    pub stmts: Vec<HirStmt<'prog>>,
    pub terminator: HirTerminator<'prog>,
}
```

`Id<HirExpr>` values are only valid within their owning block. The `for_children`/`for_children_mut` helpers handle traversal with a known gap: `for_children_mut` lacks a `Block` arm (3 of 4 callers compensate with their own explicit `Block` handling; `allocate.rs`'s `walk_init_body` does not, so nested device `MakeComposite` nodes inside block-form `if`/block expressions are silently never visited for pin allocation).

## Key Translation

| AST | HIR |
|---|---|
| `Literal::Int(42)` | `HirExprKind::Const(Value::Int(42))` |
| `ExprKind::Path(...)` | `HirExprKind::BindRef { name, id }` |
| `ExprKind::Call(...)` | `HirExprKind::Call { callee, args }` |
| Device method call | `HirExprKind::IntrinsicCall(IntrinsicCall::*)` |
| `ExprKind::Binary(...)` | `HirExprKind::Binary { op, lhs, rhs }` |
| `InitExpr { turnout, pin: ... }` | `HirExprKind::MakeComposite { ... }` |

## InitBody

```rust
pub struct InitBody<'prog> {
    pub exprs: IdVec<HirExpr<'prog>>,
    pub root: Id<HirExpr<'prog>>,
}
```

A tree of `MakeComposite` expressions representing device constructor calls. During [[HardwareAllocation]], the optimizer walks these to assign VPINs.

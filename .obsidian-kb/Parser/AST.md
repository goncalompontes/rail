# AST

**File:** `loco-core/src/parser/ast.rs`

The AST is generic over span type `S` and arena-allocated via `bumpalo::Bump`. All slice references (`&'bump [T]`) borrow from the arena.

```mermaid
classDiagram
    class Program {
        items: Vec~ProgramItem~
    }

    class ProgramItem {
        import: ImportDecl
        proc: ProcDef
        composite: CompDef
        route: RouteDef
        automation: AutomationDef
        actor: ActorBlock
        startup: StartupDef
    }

    class Expr {
        kind: ExprKind
        id: NodeId
    }

    class ExprKind {
        Literal(Literal)
        Path(Vec~Spur~)
        Call(callee, args)
        Binary(op, lhs, rhs)
        Unary(op, expr)
        If(cond, then, else?)
        Init(type, fields)
        FieldAccess(expr, name)
        MethodCall(expr, method, args)
        Block(stmts, tail?)
        Paren(expr)
    }

    class Literal {
        Int(i64)
        Float(f64) (dead)
        Bool(bool)
        String(Spur) (dead)
        Char(char) (dead)
        Unit (dead)
    }

    class Stmt {
        Let { name, ty_annot, value }
        Expr(Expr)
    }

    Program --> ProgramItem
    ProgramItem --> Expr
    ProgramItem --> Stmt
    Expr --> ExprKind
    ExprKind --> Literal
    ExprKind --> Stmt
```

## Program Structure

```
Program<'bump>
├── items: &'bump [ProgramItem<'bump>]
```

### ProgramItem variants

| Variant | Description |
|---|---|
| `Automation(AutomationDef)` | Top-level automation block |
| `Binding(BindingDecl)` | Module-level constant or device binding |
| `Composite(CompositeDef)` | Composite type definition |
| `Import(Import)` | Path-based module import |
| `Proc(ProcDef)` | Function/procedure definition |
| `Route(RouteDef)` | EXRAIL ROUTE definition |
| `Startup(StartupDef)` | Startup block (runs once on boot) |

## Core Expression Types

### Expr\<S\>
A copy handle: `kind: &ExprKind<S>`, `span: S`, `id: NodeId`. Every expression is arena-allocated.

### ExprKind\<S\> variants

| Variant | Description |
|---|---|
| `Lit(Literal)` | Literal value |
| `Path(PathIdent)` | Name reference (possibly qualified) |
| `Block(Block)` | Block expression with statements |
| `Field(Ident, Ident)` | Struct field access |
| `Call(Box<Expr>, &[Expr])` | Function call |
| `MethodCall(Box<Expr>, Ident, &[Expr])` | Method call on receiver |
| `Binary(BinaryOp, Box<Expr>, Box<Expr>)` | Binary operation |
| `Unary(UnaryOp, Box<Expr>)` | Unary operation |
| `If(Box<Expr>, Box<Block>, Option<Box<Block>>)` | Conditional |
| `Paren(Box<Expr>)` | Parenthesized expression |

### Literal
```rust
pub enum Literal {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(Spur),    // Interned string
    Char(char),
    Unit,            // Explicit unit literal
}
```

## Statement Types

```rust
pub enum Stmt<S> {
    Expr(Expr<S>),            // Expression statement
    Block(Block<S>),          // Block statement
    Binding(BindingDecl<S>),  // Local binding
    Launch(Expr<S>),          // Launch procedure (async fire-and-forget)
    Fork(Expr<S>),            // Fork execution
    Send(Ident<S>),           // Send message to actor
}
```

## Block

```rust
pub struct Block<S> {
    pub stmts: &'bump [Stmt<'bump, S>],
    pub tail: Option<Expr<'bump, S>>,  // Optional tail expression
}
```

## Procedure Definitions

```rust
pub struct ProcDef<S> {
    pub public: bool,
    pub name: Ident<S>,
    pub params: Option<&'bump [ParamDef<S>]>,
    pub ret_ty: Option<Type<'bump, S>>,
    pub intrinsic: Option<IntrinsicAttr>,   // NEVER READ — see [[KnownIssues]]
    pub body: Option<Block<'bump, S>>,
}
```

## Composite Definitions

```rust
pub struct CompositeDef<S> {
    pub name: Ident<S>,
    pub fields: Option<&'bump [FieldDef<S>]>,
    pub items: Option<&'bump [CompositeItem<'bump, S>]>,
}
```

A composite is a user-defined struct with optional methods and actors.

## Binding Declarations

```rust
pub struct BindingDecl<S> {
    pub name: Ident<S>,
    pub value: BindingKind<'bump, S>,
}

pub enum BindingKind<'bump, S> {
    Const(Expr<'bump, S>),                    // Constant (evaluated at compile time)
    Init(InitExpr<'bump, S>),                 // Device/composite instantiation
}

pub struct InitExpr<'bump, S> {
    pub ty: Type<'bump, S>,
    pub kind: InitKind<'bump, S>,
}

pub enum InitKind<'bump, S> {
    Named(&'bump [FieldInit<'bump, S>]),       // field: value
}
```

## NodeId

```rust
#[derive(Clone, Copy)]
pub struct NodeId(u32);
```

Every AST node carries a stable `NodeId` used for side tables during [[NameResolution]] and [[TypeChecker|type checking]].

## Dead Code in AST

Two features are parsed but never consumed downstream:

- **`ProcDef.intrinsic: Option<Spur>`** — Parsed from `#[intrinsic(Name)]` attribute but never read by any pass. See [[KnownIssues]].
- **`Literal::Float(f64)` / `Literal::String(Spur)` / `Literal::Char(char)` / `Literal::Unit`** — Declared in the AST but the grammar does not parse them (no combinator wired). Only `Int` and `Bool` literals are constructible.

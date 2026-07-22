//! ast types for rail programs.
//!
//! every ast node is generic over a span type `S` (defaults to
//! `shared::span::Span`, a byte range paired with the interned file it
//! came from). this lets downstream passes swap in richer span types
//! without changing the tree shape — the parser combinators themselves
//! stay generic over the span's file-context type (see `parser::mod`),
//! but real parsed programs (and everything after them: name resolution,
//! type checking, HIR) always use this default.
//!
//! most nodes also carry a [`NodeId`] (assigned during parsing) so that
//! later passes can build side-tables (resolution maps, type annotations)
//! indexed by node identity without mutating the tree.
//!
//! arena allocation via [`bumpalo::Bump`] means we never have to worry
//! about ownership: the arena owns everything and drops it all at once.

use std::ops::Deref;
use std::path::PathBuf;

use bumpalo::Bump;
use lasso::Spur;

use crate::shared::span::Span as SimpleSpan;

use crate::shared::interner;
use crate::parser::NodeId;

/// a named identifier: the interned name + source location + node id.
///
/// `Ident` is the smallest unit of name resolution. every use of an
/// identifier in the source (variable, type, function, state, field)
/// produces an `Ident` with a unique `NodeId`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ident<S = SimpleSpan> {
    pub name: Spur,
    pub span: S,
    pub id: NodeId,
}

impl Deref for Ident {
    type Target = Spur;

    fn deref(&self) -> &Self::Target {
        &self.name
    }
}

impl<S> Ident<S> {
    /// Creates a new identifier with the given interned name, source span, and node id.
    pub fn new(name: Spur, span: S, id: NodeId) -> Self {
        Ident { name, span, id }
    }
}

/// a handle to an arena-allocated expression node.
///
/// the expression variant lives in the bump arena; `Expr` itself is `Copy`-sized
/// (a pointer + span + node id) so it can be freely passed around without
/// additional allocation. this is the standard rustc pattern: the enum data
/// is behind a `&` into the arena, and the handle is what you thread through
/// visitors and transformers.
#[derive(Debug, Clone, Copy)]
pub struct Expr<'bump, S = SimpleSpan> {
    pub kind: &'bump ExprKind<'bump, S>,
    pub span: S,
    pub id: NodeId,
}

/// compile-time literal values.
///
/// note: `Int` is `i64` (not the target's `int` width) because rail
/// constants are compile-time only; the actual width matters only
/// when generating exrail output.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Int(i64),
    Float(f64),
    Bool(bool),
    /// interned string content (for descriptions, labels, etc.).
    String(Spur),
    /// A single character literal (e.g. `'a'`, `'1'`).
    Char(char),
    /// Unit type — represents the absence of a meaningful value.
    /// Used as the type of expressions that produce no value (e.g. empty blocks,
    /// if-expressions without an else branch).
    Unit,
}

/// expression kind — the tagged inner representation of an [`Expr`].
///
/// every variant except `Lit` is arena-allocated. recursive sub-expressions
/// use the [`Expr`] handle type (`Copy`), which points back into the same arena.
///
/// postfix operations (field access, method calls, function calls) are
/// modelled as separate variants because name resolution skips them —
/// they are resolved later during type checking via method lookup.
/// this matches rustc's approach where prefix names are resolved during
/// name resolution while postfix (`.` access) is deferred.
#[derive(Debug, Clone)]
pub enum ExprKind<'bump, S = SimpleSpan> {
    /// a literal value.
    Lit(Literal),
    /// a name reference (possibly qualified with `::`).
    /// this is the only variant that name resolution touches directly.
    Path(PathIdent<'bump, S>),
    /// a braced block in expression position.
    Block(&'bump Block<'bump, S>),

    // -- postfix chains --------------------------------------------------------
    /// field access: `receiver.field`
    Field {
        receiver: Expr<'bump, S>,
        name: Spur,
    },
    /// function call: `callee(args)`
    Call {
        callee: Expr<'bump, S>,
        args: &'bump [Expr<'bump, S>],
    },
    /// method call: `receiver.method(args)`
    MethodCall {
        proc: Expr<'bump, S>,
        method: Spur,
        args: &'bump [Expr<'bump, S>],
    },

    // -- operators -------------------------------------------------------------
    /// binary operation: `lhs op rhs`
    Binary {
        lhs: Expr<'bump, S>,
        rhs: Expr<'bump, S>,
        op: BinaryOp,
    },
    /// unary operation: `op expr`
    Unary { op: UnaryOp, expr: Expr<'bump, S> },

    // -- conditional -----------------------------------------------------------
    /// if-expression: `if cond then_expr [else else_expr]`
    If {
        cond: Expr<'bump, S>,
        then: Expr<'bump, S>,
        else_: Option<Expr<'bump, S>>,
    },

    /// grouped expression: `(expr)`
    Paren(Expr<'bump, S>),
}

// ── Expr constructors (on ExprKind, return the Copy handle) ─────────

impl<'bump, S: Copy> ExprKind<'bump, S> {
    /// internal helper: allocates the kind into the arena, returns a handle.
    fn alloc(arena: &'bump Bump, kind: ExprKind<'bump, S>, span: S, id: NodeId) -> Expr<'bump, S> {
        Expr {
            kind: arena.alloc(kind),
            span,
            id,
        }
    }

    // -- one constructor per variant, all accepting a NodeId -------------

    /// Creates a literal expression node.
    pub fn literal(arena: &'bump Bump, span: S, lit: Literal, id: NodeId) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Lit(lit), span, id)
    }

    /// Creates a path expression node.
    pub fn path(
        arena: &'bump Bump,
        span: S,
        path: PathIdent<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Path(path), span, id)
    }

    /// Creates a block expression node.
    pub fn block_expr(
        arena: &'bump Bump,
        span: S,
        block: &'bump Block<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Block(block), span, id)
    }

    /// Creates a unary operation expression node.
    pub fn unary(
        arena: &'bump Bump,
        span: S,
        op: UnaryOp,
        expr: Expr<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Unary { op, expr }, span, id)
    }

    /// Creates a binary operation expression node.
    pub fn binary(
        arena: &'bump Bump,
        span: S,
        lhs: Expr<'bump, S>,
        op: BinaryOp,
        rhs: Expr<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Binary { lhs, rhs, op }, span, id)
    }

    /// Creates an if-expression node.
    pub fn if_expr(
        arena: &'bump Bump,
        span: S,
        cond: Expr<'bump, S>,
        then: Expr<'bump, S>,
        else_: Option<Expr<'bump, S>>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::If { cond, then, else_ }, span, id)
    }

    /// Creates a parenthesized expression node.
    pub fn paren(arena: &'bump Bump, span: S, inner: Expr<'bump, S>, id: NodeId) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Paren(inner), span, id)
    }

    /// Creates a field access expression node.
    pub fn field(
        arena: &'bump Bump,
        span: S,
        receiver: Expr<'bump, S>,
        name: Spur,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Field { receiver, name }, span, id)
    }

    /// Creates a function call expression node.
    pub fn call(
        arena: &'bump Bump,
        span: S,
        callee: Expr<'bump, S>,
        args: &'bump [Expr<'bump, S>],
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Call { callee, args }, span, id)
    }

    /// Creates a method call expression node.
    pub fn method_call(
        arena: &'bump Bump,
        span: S,
        callee: Expr<'bump, S>,
        method: Spur,
        args: &'bump [Expr<'bump, S>],
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(
            arena,
            ExprKind::MethodCall {
                proc: callee,
                method,
                args,
            },
            span,
            id,
        )
    }
}

/// a qualified path: `foo::bar::Baz`.
///
/// used in import declarations and in expression position when the user
/// writes a multi-segment path. the `id` field is the `NodeId` of the
/// *first* segment, which is what name resolution records against.
#[derive(Debug, Clone)]
pub struct PathIdent<'bump, S = SimpleSpan> {
    pub segments: &'bump [Ident<S>],
    pub span: S,
    pub id: NodeId,
}

impl<S> PathIdent<'_, S> {
    /// converts this path to a filesystem path (used for import resolution).
    pub fn to_file_path(&self) -> PathBuf {
        let mut buf = PathBuf::new();
        for segment in self.segments {
            buf.push(interner::resolve(segment.name));
        }
        buf
    }
}

impl<'bump, S> PathIdent<'bump, S> {
    /// Creates a new path identifier from segments, span, and node id.
    pub fn new(segments: &'bump [Ident<S>], span: S, id: NodeId) -> Self {
        PathIdent { segments, span, id }
    }
}

/// binary operators in order of increasing precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Add,
    Sub,
}

/// unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Not,
    Neg,
}

/// a braced block of statements: `{ stmt1; stmt2 }`.
///
/// A braced block: `{ stmt1; stmt2; tail_expr }`.
///
/// The `tail` is the optional bare expression without a trailing semicolon.
/// If `tail` is `None`, the block evaluates to `Unit`. If `tail` is `Some`,
/// the block evaluates to that expression.
///
/// `Block` does not have its own `NodeId` — the things inside it (statements,
/// expressions) carry their own ids.
#[derive(Debug, Clone)]
pub struct Block<'bump, S = SimpleSpan> {
    pub stmts: &'bump [Stmt<'bump, S>],
    /// The bare tail expression (no semicolon). The block evaluates to this.
    pub tail: Option<Expr<'bump, S>>,
}

impl<'bump, S> Block<'bump, S> {
    /// Allocates a new block with the given statements and optional tail expression.
    pub fn new(
        arena: &'bump Bump,
        stmts: &'bump [Stmt<'bump, S>],
        tail: Option<Expr<'bump, S>>,
    ) -> &'bump Self {
        arena.alloc(Block { stmts, tail })
    }
}

/// a statement inside a block.
///
/// `Stmt::Binding` carries the let-binding's `name` (an `Ident` with its
/// own `NodeId`) so that name resolution can record the definition. the
/// binding *itself* is a definition site, not a use site.
#[derive(Debug, Clone)]
pub enum Stmt<'bump, S = SimpleSpan> {
    /// an expression used as a statement (discards its value).
    Expr(Expr<'bump, S>),
    /// a nested braced block.
    Block(&'bump Block<'bump, S>),
    /// a `let name = expr` binding.
    Binding {
        name: Ident<S>,
        value: Expr<'bump, S>,
        span: S,
    },
    /// a `launch call_expr` statement — spawns a proc as a concurrent task.
    /// `call_expr` must be a Call or MethodCall expression.
    Launch {
        call: Expr<'bump, S>,
        span: S,
    },
    /// a `fork call_expr` statement — spawns a proc/route/automation
    /// as a concurrent task sharing the current loco.
    /// `call_expr` must be a Call or MethodCall expression.
    Fork {
        call: Expr<'bump, S>,
        span: S,
    },
    /// a `send loco_expr call_expr` statement — spawns a proc/route/automation
    /// as a concurrent task with a specific loco.
    /// `call_expr` must be a Call or MethodCall expression.
    Send {
        loco: Expr<'bump, S>,
        call: Expr<'bump, S>,
        span: S,
    },
}

/// an import declaration at the top of a file.
#[derive(Debug, Clone)]
pub enum ImportDecl<'bump, S = SimpleSpan> {
    /// `import path::*` — imports all exported names from the target module.
    Wildcard { path: PathIdent<'bump, S>, span: S },
    /// `import path::{Name1, Name2}` — imports only the listed names.
    Selected {
        path: PathIdent<'bump, S>,
        names: &'bump [Spur],
    },
}

impl<S> ImportDecl<'_, S> {
    pub fn to_file_path(&self) -> PathBuf {
        match self {
            ImportDecl::Wildcard { path, .. } | ImportDecl::Selected { path, .. } => {
                path.to_file_path()
            }
        }
    }
}

/// a named type reference.
///
/// the `id` field allows name resolution to record which `Type` use-site
/// resolved to which definition.
#[derive(Debug, Clone)]
pub struct Type<'bump, S = SimpleSpan> {
    pub path: PathIdent<'bump, S>,
    pub id: NodeId,
}

impl<'bump, S> Type<'bump, S> {
    /// Creates a new type reference from a path and node id.
    pub fn new(path: PathIdent<'bump, S>, id: NodeId) -> Self {
        Type { path, id }
    }
}

/// a parameter in a procedure signature: `name: Type`.
///
/// the parameter's *name* is an `Ident` (with its own `NodeId`) —
/// name resolution records it as a definition in the value namespace.
#[derive(Debug, Clone)]
pub struct Param<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub ty: Type<'bump, S>,
    pub span: S,
}

impl<'bump, S> Param<'bump, S> {
    /// Creates a new parameter from name, type annotation, and span.
    pub fn new(name: Ident<S>, ty: Type<'bump, S>, span: S) -> Self {
        Param { name, ty, span }
    }
}

/// Whether a procedure definition is public (exported) or private to the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

/// Whether an actor state is the initial (entry) state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitialState {
    No,
    Yes,
}

/// a procedure definition: `[pub] proc name(params) [-> RetType] { body }`.
///
/// the `id` field is the `NodeId` for the procedure's *defining* name —
/// other modules reference this id when they import the proc.
#[derive(Debug, Clone)]
pub struct ProcDef<'bump, S = SimpleSpan> {
    pub public: Visibility,
    pub name: Ident<S>,
    pub params: &'bump [Param<'bump, S>],
    pub ret_ty: Option<Type<'bump, S>>,
    pub intrinsic: Option<Spur>,
    pub body: &'bump Block<'bump, S>,
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> ProcDef<'bump, S> {
    /// Allocates a new procedure definition into the arena.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        arena: &'bump Bump,
        public: Visibility,
        name: Ident<S>,
        params: &'bump [Param<'bump, S>],
        ret_ty: Option<Type<'bump, S>>,
        intrinsic: Option<Spur>,
        body: &'bump Block<'bump, S>,
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(ProcDef {
            public,
            name,
            params,
            ret_ty,
            intrinsic,
            body,
            span,
            id,
        })
    }
}

/// a composite type definition: groups devices and actors.
#[derive(Debug, Clone)]
pub struct CompositeDef<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub fields: &'bump [CompositeField<'bump, S>],
    pub items: &'bump [CompositeItem<'bump, S>],
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> CompositeDef<'bump, S> {
    /// Allocates a new composite type definition into the arena.
    pub fn new(
        arena: &'bump Bump,
        name: Ident<S>,
        fields: &'bump [CompositeField<'bump, S>],
        items: &'bump [CompositeItem<'bump, S>],
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(CompositeDef {
            name,
            fields,
            items,
            span,
            id,
        })
    }
}

/// a typed field in a composite parameter list.
///
/// the field name is an `Ident` and is added to the value namespace
/// when the composite body is resolved.
#[derive(Debug, Clone)]
pub struct CompositeField<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub ty: Type<'bump, S>,
    pub span: S,
}

impl<'bump, S> CompositeField<'bump, S> {
    /// Creates a new composite field from name, type, and span.
    pub fn new(name: Ident<S>, ty: Type<'bump, S>, span: S) -> Self {
        CompositeField { name, ty, span }
    }
}

/// an item inside a composite body: a procedure or an actor.
#[derive(Debug, Clone)]
pub enum CompositeItem<'bump, S = SimpleSpan> {
    Proc(&'bump ProcDef<'bump, S>),
    Actor(&'bump ActorDef<'bump, S>),
}

/// an anonymous actor (state machine) definition inside a composite.
#[derive(Debug, Clone)]
pub struct ActorDef<'bump, S = SimpleSpan> {
    pub states: &'bump [ActorState<'bump, S>],
    pub span: S,
}

impl<'bump, S> ActorDef<'bump, S> {
    /// Allocates a new actor (state machine) definition into the arena.
    pub fn new(arena: &'bump Bump, states: &'bump [ActorState<'bump, S>], span: S) -> &'bump Self {
        arena.alloc(ActorDef { states, span })
    }
}

/// a single state in an actor state machine.
///
/// the state name is an `Ident` — it goes into the *state* namespace
/// (separate from both types and values) during name resolution.
#[derive(Debug, Clone)]
pub struct ActorState<'bump, S = SimpleSpan> {
    pub initial: InitialState,
    pub name: Ident<S>,
    pub transitions: &'bump [ActorTransition<'bump, S>],
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> ActorState<'bump, S> {
    /// Creates a new actor state with the given name, transitions, and span.
    pub fn new(
        initial: InitialState,
        name: Ident<S>,
        transitions: &'bump [ActorTransition<'bump, S>],
        span: S,
        id: NodeId,
    ) -> Self {
        ActorState {
            initial,
            name,
            transitions,
            span,
            id,
        }
    }
}

/// a transition rule inside an actor state.
///
/// `target` is the state name this transition leads to — it resolves in the
/// state namespace. the condition and action are expressions that may contain
/// name references (resolved in the value / type namespaces).
#[derive(Debug, Clone)]
pub struct ActorTransition<'bump, S = SimpleSpan> {
    pub target: Ident<S>,
    /// the event condition (e.g. `sensor.active`).
    pub condition: Option<Expr<'bump, S>>,
    /// the action expression (e.g. a block `{ ... }`).
    pub action: Option<Expr<'bump, S>>,
    pub span: S,
}

impl<'bump, S> ActorTransition<'bump, S> {
    /// Creates a new transition rule with target state, optional condition, and optional action.
    pub fn new(
        target: Ident<S>,
        condition: Option<Expr<'bump, S>>,
        action: Option<Expr<'bump, S>>,
        span: S,
    ) -> Self {
        ActorTransition {
            target,
            condition,
            action,
            span,
        }
    }
}

/// a top-level binding declaration: `let name = value`.
#[derive(Debug, Clone)]
pub struct BindingDecl<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub value: BindingKind<'bump, S>,
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> BindingDecl<'bump, S> {
    /// Allocates a new binding declaration into the arena.
    pub fn new(
        arena: &'bump Bump,
        name: Ident<S>,
        value: BindingKind<'bump, S>,
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(BindingDecl {
            name,
            value,
            span,
            id,
        })
    }
}

/// the kind of value in a binding declaration.
#[derive(Debug, Clone)]
pub enum BindingKind<'bump, S = SimpleSpan> {
    /// `let name = const 42` — compile-time constant expression.
    Const(Expr<'bump, S>),
    /// `let name = new Sensor(pin)` — device or composite instantiation.
    Init(InitExpr<'bump, S>),
}

/// the right-hand side of a `new` instantiation.
#[derive(Debug, Clone)]
pub struct InitExpr<'bump, S = SimpleSpan> {
    pub ty: Type<'bump, S>,
    pub kind: InitKind<'bump, S>,
    pub span: S,
}

impl<'bump, S> InitExpr<'bump, S> {
    /// Creates a new init expression from type, kind, and span.
    pub fn new(ty: Type<'bump, S>, kind: InitKind<'bump, S>, span: S) -> Self {
        InitExpr { ty, kind, span }
    }
}

/// how arguments are passed in a `new` instantiation.
#[derive(Debug, Clone)]
pub enum InitKind<'bump, S = SimpleSpan> {
    /// `new Type { field1: val1, field2: val2 }`
    Named(&'bump [FieldInit<'bump, S>]),
}

/// a named field initializer inside `new Type { ... }`.
#[derive(Debug, Clone)]
pub struct FieldInit<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub value: FieldValue<'bump, S>,
    pub span: S,
}

impl<'bump, S> FieldInit<'bump, S> {
    /// Creates a new field initializer from name, value, and span.
    pub fn new(name: Ident<S>, value: FieldValue<'bump, S>, span: S) -> Self {
        FieldInit { name, value, span }
    }
}

/// the value assigned to a field in a composite wiring expression.
#[derive(Debug, Clone)]
pub enum FieldValue<'bump, S = SimpleSpan> {
    /// references an existing binding by name (resolved in value namespace).
    Ref(Ident<S>),
    /// inline instantiation: `new Type { ... }`.
    Inline(InitExpr<'bump, S>),
    /// an arbitrary expression (literal, path, binary op, etc.).
    Expr(Expr<'bump, S>),
}

/// a route definition: `route name = "<description>" { body }`.
///
/// routes are named blocks of actions that can be triggered from throttles.
/// they compile to EXRAIL's ROUTE macro.
#[derive(Debug, Clone)]
pub struct RouteDef<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub description: Spur,
    pub body: &'bump Block<'bump, S>,
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> RouteDef<'bump, S> {
    /// Allocates a new route definition into the arena.
    pub fn new(
        arena: &'bump Bump,
        name: Ident<S>,
        description: Spur,
        body: &'bump Block<'bump, S>,
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(RouteDef {
            name,
            description,
            body,
            span,
            id,
        })
    }
}

/// an automation definition: `automation name = "<description>" { body }`.
///
/// automations are named blocks that run in a loop and can be handed off
/// to throttles at runtime. they compile to EXRAIL's AUTOMATION macro.
#[derive(Debug, Clone)]
pub struct AutomationDef<'bump, S = SimpleSpan> {
    pub name: Ident<S>,
    pub description: Spur,
    pub body: &'bump Block<'bump, S>,
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> AutomationDef<'bump, S> {
    /// Allocates a new automation definition into the arena.
    pub fn new(
        arena: &'bump Bump,
        name: Ident<S>,
        description: Spur,
        body: &'bump Block<'bump, S>,
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(AutomationDef {
            name,
            description,
            body,
            span,
            id,
        })
    }
}

/// an event handler: `on <condition> { body }`.
///
/// `condition` must type-check to `Ty::Condition` (one of the six
/// device-condition methods, e.g. `signal.is_red()`) — enforced at
/// typecheck time, not by the grammar, since the trigger is syntactically
/// just an arbitrary expression. compiles to a real EXRAIL `ON*` handler
/// (e.g. `ONRED(id) { body } DONE`).
#[derive(Debug, Clone)]
pub struct EventHandlerDecl<'bump, S = SimpleSpan> {
    pub condition: Expr<'bump, S>,
    pub body: &'bump Block<'bump, S>,
    pub span: S,
    pub id: NodeId,
}

impl<'bump, S> EventHandlerDecl<'bump, S> {
    /// Allocates a new event handler declaration into the arena.
    pub fn new(
        arena: &'bump Bump,
        condition: Expr<'bump, S>,
        body: &'bump Block<'bump, S>,
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(EventHandlerDecl {
            condition,
            body,
            span,
            id,
        })
    }
}

/// a top-level item in a rail program.
#[derive(Debug, Clone)]
pub enum ProgramItem<'bump, S = SimpleSpan> {
    Automation(&'bump AutomationDef<'bump, S>),
    Binding(&'bump BindingDecl<'bump, S>),
    Composite(&'bump CompositeDef<'bump, S>),
    EventHandler(&'bump EventHandlerDecl<'bump, S>),
    Import(&'bump ImportDecl<'bump, S>),
    Proc(&'bump ProcDef<'bump, S>),
    Route(&'bump RouteDef<'bump, S>),
    Startup(&'bump Block<'bump, S>),
}

/// the root of a parsed rail program.
///
/// a `Program` is just an ordered list of top-level items.
/// there is no `layout { }` wrapper — the file *is* the program.
#[derive(Debug, Clone)]
pub struct Program<'bump, S = SimpleSpan> {
    pub items: &'bump [ProgramItem<'bump, S>],
}

impl<'bump, S> Program<'bump, S> {
    /// Allocates a new program node with the given top-level items into the arena.
    pub fn new(arena: &'bump Bump, items: &'bump [ProgramItem<'bump, S>]) -> &'bump Self {
        arena.alloc(Program { items })
    }
}

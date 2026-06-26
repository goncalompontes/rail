//! ast types for rail programs.
//!
//! every ast node is generic over a span type `S` (defaults to [`SimpleSpan`]).
//! this lets downstream passes swap in richer span types (e.g. for error
//! reporting) without changing the tree shape.
//!
//! most nodes also carry a [`NodeId`] (assigned during parsing) so that
//! later passes can build side-tables (resolution maps, type annotations)
//! indexed by node identity without mutating the tree.
//!
//! arena allocation via [`bumpalo::Bump`] means we never have to worry
//! about ownership: the arena owns everything and drops it all at once.

use std::path::PathBuf;

use bumpalo::Bump;
use chumsky::span::SimpleSpan;
use lasso::Spur;

use crate::interner;
use crate::parser::NodeId;

/// a named identifier: the interned name + source location + node id.
///
/// `Ident` is the smallest unit of name resolution. every use of an
/// identifier in the source (variable, type, function, state, field)
/// produces an `Ident` with a unique `NodeId`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ident<S = SimpleSpan> {
    /// the interned string representation of this identifier.
    pub name: Spur,
    /// the source location span for this identifier token.
    pub span: S,
    /// unique node id, assigned during parsing.
    pub id: NodeId,
}

impl<S> Ident<S> {
    /// Constructs a new `Ident` from its components.
    pub fn new(name: Spur, span: S, id: NodeId) -> Self {
        Ident { name, span, id }
    }
}

/// an attribute annotation attached to a declaration: `#[name("arg1", "arg2")]`.
///
/// attributes provide metadata about declarations — the most common use is
/// `#[intrinsic("command_name")]` on proc declarations to mark them as
/// built-in EXRAIL operations.
///
/// currently only supports string literal arguments (interned as [`Spur`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute<S = SimpleSpan> {
    /// the attribute name (e.g. "intrinsic").
    pub name: Spur,
    /// string arguments to the attribute (e.g. \["on"\] in `#[intrinsic("on")]`).
    pub args: Vec<Spur>,
    /// source location for the entire attribute.
    pub span: S,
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
    /// pointer into the bump arena holding the actual [`ExprKind`] data.
    pub kind: &'bump ExprKind<'bump, S>,
    /// the source location span for the entire expression.
    pub span: S,
    /// unique node id, assigned during parsing.
    pub id: NodeId,
}

impl<S> Expr<'_, S> {}

/// compile-time literal values.
///
/// note: `Int` is `i64` (not the target's `int` width) because rail
/// constants are compile-time only; the actual width matters only
/// when generating exrail output.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    /// an integer constant (e.g. `42`).
    Int(i64),
    /// a floating-point constant (e.g. `3.14`).
    Float(f64),
    /// a boolean constant (`true` or `false`).
    Bool(bool),
    /// a string constant — content is interned via [`crate::interner::intern`].
    String(Spur),
    /// Unit type — represents the absence of a meaningful value.
    /// used as the type of expressions that produce no value (e.g. empty blocks,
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
    ///
    /// this is the only variant that name resolution touches directly.
    /// all other names (in postfix position) are resolved during type checking.
    Path(PathIdent<'bump, S>),
    /// a braced block in expression position.
    Block(&'bump Block<'bump, S>),

    // -- postfix chains --------------------------------------------------------
    /// field access: `receiver.field`
    ///
    /// postfix — name resolution skips this, type checking resolves the field.
    Field {
        /// the expression whose field is being accessed.
        receiver: Expr<'bump, S>,
        /// the field name (interned).
        name: Spur,
    },
    /// function call: `callee(args)`
    ///
    /// postfix — name resolution resolves the callee path, then type checking
    /// validates arity and argument types.
    Call {
        /// the expression producing the callee value.
        callee: Expr<'bump, S>,
        /// the argument expressions.
        args: &'bump [Expr<'bump, S>],
    },
    /// method call: `receiver.method(args)`
    ///
    /// postfix — name resolution skips this entirely; type checking performs
    /// method lookup on the receiver's type.
    MethodCall {
        /// the receiver expression (the value before the `.`).
        callee: Expr<'bump, S>,
        /// the method name (interned).
        method: Spur,
        /// the argument expressions (excluding the receiver).
        args: &'bump [Expr<'bump, S>],
    },

    // -- operators -------------------------------------------------------------
    /// binary operation: `lhs op rhs`
    Binary {
        /// the left-hand side expression.
        lhs: Expr<'bump, S>,
        /// the right-hand side expression.
        rhs: Expr<'bump, S>,
        /// the binary operator.
        op: BinaryOp,
    },
    /// unary operation: `op expr`
    Unary {
        /// the unary operator.
        op: UnaryOp,
        /// the operand expression.
        expr: Expr<'bump, S>,
    },

    // -- conditional -----------------------------------------------------------
    /// if-expression: `if cond then_expr [else else_expr]`
    If {
        /// the condition expression.
        cond: Expr<'bump, S>,
        /// the expression evaluated when the condition is true.
        then: Expr<'bump, S>,
        /// optional else branch — evaluates when the condition is false.
        /// if omitted, the entire expression has type [`Unit`](Literal::Unit).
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
    //
    // each constructor:
    //   1. wraps the variant data into the corresponding [`ExprKind`]
    //   2. allocates it into the bump arena
    //   3. returns the lightweight [`Expr`] handle (Copy)

    /// Constructs a [`Lit`](ExprKind::Lit) expression node.
    pub fn literal(arena: &'bump Bump, span: S, lit: Literal, id: NodeId) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Lit(lit), span, id)
    }

    /// Constructs a [`Path`](ExprKind::Path) expression node.
    pub fn path(
        arena: &'bump Bump,
        span: S,
        path: PathIdent<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Path(path), span, id)
    }

    /// Constructs a [`Block`](ExprKind::Block) expression node.
    pub fn block_expr(
        arena: &'bump Bump,
        span: S,
        block: &'bump Block<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Block(block), span, id)
    }

    /// Constructs a [`Unary`](ExprKind::Unary) expression node.
    pub fn unary(
        arena: &'bump Bump,
        span: S,
        op: UnaryOp,
        expr: Expr<'bump, S>,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Unary { op, expr }, span, id)
    }

    /// Constructs a [`Binary`](ExprKind::Binary) expression node.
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

    /// Constructs an [`If`](ExprKind::If) expression node.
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

    /// Constructs a [`Paren`](ExprKind::Paren) expression node.
    pub fn paren(arena: &'bump Bump, span: S, inner: Expr<'bump, S>, id: NodeId) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Paren(inner), span, id)
    }

    /// Constructs a [`Field`](ExprKind::Field) expression node.
    pub fn field(
        arena: &'bump Bump,
        span: S,
        receiver: Expr<'bump, S>,
        name: Spur,
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Field { receiver, name }, span, id)
    }

    /// Constructs a [`Call`](ExprKind::Call) expression node.
    pub fn call(
        arena: &'bump Bump,
        span: S,
        callee: Expr<'bump, S>,
        args: &'bump [Expr<'bump, S>],
        id: NodeId,
    ) -> Expr<'bump, S> {
        Self::alloc(arena, ExprKind::Call { callee, args }, span, id)
    }

    /// Constructs a [`MethodCall`](ExprKind::MethodCall) expression node.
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
                callee,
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
    /// the path segments in order (e.g. `[foo, bar, Baz]` for `foo::bar::Baz`).
    pub segments: &'bump [Ident<S>],
    /// the source location span for the entire path.
    pub span: S,
    /// node id of the *first* segment — name resolution records against this.
    pub id: NodeId,
}

impl<S> PathIdent<'_, S> {
    /// converts this path to a filesystem path (used for import resolution).
    ///
    /// each segment is resolved via [`interner::resolve`] and joined into a
    /// [`PathBuf`] with the system separator.
    pub fn to_file_path(&self) -> PathBuf {
        let mut buf = PathBuf::new();
        for segment in self.segments {
            buf.push(interner::resolve(segment.name));
        }
        buf
    }
}

impl<'bump, S> PathIdent<'bump, S> {
    /// Constructs a new `PathIdent` from its components.
    pub fn new(segments: &'bump [Ident<S>], span: S, id: NodeId) -> Self {
        PathIdent { segments, span, id }
    }
}

/// binary operators in order of increasing precedence.
///
/// the order of variants defines the precedence: later variants bind tighter.
/// currently two levels: logical (`or`, `and`, comparisons) then arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    /// logical or: `a or b`
    Or,
    /// logical and: `a and b`
    And,
    /// equality: `a == b`
    Eq,
    /// inequality: `a != b`
    Ne,
    /// less than: `a < b`
    Lt,
    /// greater than: `a > b`
    Gt,
    /// less than or equal: `a <= b`
    Le,
    /// greater than or equal: `a >= b`
    Ge,
    /// addition: `a + b`
    Add,
    /// subtraction: `a - b`
    Sub,
}

/// unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// logical negation: `not expr`
    Not,
    /// arithmetic negation: `-expr`
    Neg,
}

/// a braced block of statements: `{ stmt1; stmt2 }`.
///
/// note: `Block` does not have its own `NodeId` because blocks are not
/// directly referenced in name resolution — the things *inside* them
/// (statements, expressions) carry their own ids.
#[derive(Debug, Clone)]
pub struct Block<'bump, S = SimpleSpan> {
    /// the ordered list of statements inside the block.
    pub stmts: &'bump [Stmt<'bump, S>],
}

impl<'bump, S> Block<'bump, S> {
    /// Allocates a new `Block` into the bump arena, returning a reference.
    ///
    /// the statements slice is expected to already live in the arena.
    pub fn new(arena: &'bump Bump, stmts: &'bump [Stmt<'bump, S>]) -> &'bump Self {
        arena.alloc(Block { stmts })
    }
}

/// a statement inside a block.
///
/// `Stmt::Binding` carries the let-binding's `name` (an `Ident` with its
/// own `NodeId`) so that name resolution can record the definition. the
/// binding *itself* is a definition site, not a use site.
#[derive(Debug, Clone)]
pub enum Stmt<'bump, S = SimpleSpan> {
    /// an expression used as a statement (its value is discarded).
    Expr(Expr<'bump, S>),
    /// a nested braced block in statement position.
    Block(&'bump Block<'bump, S>),
    /// a `let name = expr` binding.
    Binding {
        /// the name being bound (definition site in the value namespace).
        name: Ident<S>,
        /// the expression producing the bound value.
        value: Expr<'bump, S>,
        /// source location for the entire binding.
        span: S,
    },
}

/// an import declaration at the top of a file.
#[derive(Debug, Clone)]
pub enum ImportDecl<'bump, S = SimpleSpan> {
    /// `import path::*` — imports all exported names from the target module.
    Wildcard {
        /// the module path to import from.
        path: PathIdent<'bump, S>,
        /// source location for the entire declaration.
        span: S,
    },
    /// `import path::{Name1, Name2}` — imports only the listed names.
    Selected {
        /// the module path to import from.
        path: PathIdent<'bump, S>,
        /// the specific names to import (interned).
        names: &'bump [Spur],
    },
}

impl<S> ImportDecl<'_, S> {
    /// Extracts the filesystem path from the import's module path.
    ///
    /// used during module resolution to locate the source file.
    pub fn to_file_path(&self) -> PathBuf {
        match self {
            ImportDecl::Wildcard { path, .. } | ImportDecl::Selected { path, .. } => {
                path.to_file_path()
            }
        }
    }
}

/// a named type reference (e.g. `Int`, `Bool`, `Sensor`).
///
/// the `id` field allows name resolution to record which `Type` use-site
/// resolved to which definition.
#[derive(Debug, Clone)]
pub struct Type<'bump, S = SimpleSpan> {
    /// the path naming this type (may be multi-segment for qualified names).
    pub path: PathIdent<'bump, S>,
    /// node id for the type use-site — name resolution records against this.
    pub id: NodeId,
}

impl<'bump, S> Type<'bump, S> {
    /// Constructs a new `Type` reference.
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
    /// the parameter name (definition site in the value namespace).
    pub name: Ident<S>,
    /// the declared type of this parameter.
    pub ty: Type<'bump, S>,
    /// source location for the entire parameter declaration.
    pub span: S,
}

impl<'bump, S> Param<'bump, S> {
    /// Constructs a new `Param`.
    pub fn new(name: Ident<S>, ty: Type<'bump, S>, span: S) -> Self {
        Param { name, ty, span }
    }
}

/// a procedure definition: `[pub] proc name(params) [-> RetType] { body }`.
///
/// the `id` field is the `NodeId` for the procedure's *defining* name —
/// other modules reference this id when they import the proc.
#[derive(Debug, Clone)]
pub struct ProcDef<'bump, S = SimpleSpan> {
    /// whether this procedure is visible outside its module.
    pub public: bool,
    /// attribute annotations on this procedure (e.g. `#[intrinsic("on")]`).
    /// empty for normal procedures.
    pub attributes: Vec<Attribute<S>>,
    /// the procedure name (definition site in the value namespace).
    pub name: Ident<S>,
    /// ordered list of formal parameters.
    pub params: &'bump [Param<'bump, S>],
    /// optional return type annotation.
    pub ret_ty: Option<Type<'bump, S>>,
    /// the procedure body (a braced block).
    pub body: &'bump Block<'bump, S>,
    /// source location for the entire procedure definition.
    pub span: S,
    /// node id — other modules reference this when importing the proc.
    pub id: NodeId,
}

impl<'bump, S> ProcDef<'bump, S> {
    /// Allocates a new `ProcDef` into the bump arena, returning a reference.
    ///
    /// all slices (params, body) are expected to already live in the arena.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        arena: &'bump Bump,
        public: bool,
        attributes: Vec<Attribute<S>>,
        name: Ident<S>,
        params: &'bump [Param<'bump, S>],
        ret_ty: Option<Type<'bump, S>>,
        body: &'bump Block<'bump, S>,
        span: S,
        id: NodeId,
    ) -> &'bump Self {
        arena.alloc(ProcDef {
            public,
            attributes,
            name,
            params,
            ret_ty,
            body,
            span,
            id,
        })
    }

    /// Returns the intrinsic command name if this proc has an `#[intrinsic("...")]` attribute.
    ///
    /// Intrinsic procs map to built-in EXRAIL operations (pin ON/OFF, delay,
    /// sensor reads) and are handled specially during code generation.
    pub fn intrinsic_name(&self) -> Option<Spur> {
        let intrinsic = interner::intern("intrinsic");
        self.attributes
            .iter()
            .find(|a| a.name == intrinsic)
            .and_then(|attr| attr.args.first().copied())
    }
}

/// a composite type definition: groups device/actor fields and member procedures.
///
/// composites are the Rail equivalent of a struct or class: they bundle typed
/// fields together with procedures and actor state machines that operate on
/// those fields.
#[derive(Debug, Clone)]
pub struct CompositeDef<'bump, S = SimpleSpan> {
    /// the composite type name (definition site in the type namespace).
    pub name: Ident<S>,
    /// the typed parameter/field list for this composite.
    pub fields: &'bump [CompositeField<'bump, S>],
    /// procedures and actors defined inside this composite.
    pub items: &'bump [CompositeItem<'bump, S>],
    /// source location for the entire composite definition.
    pub span: S,
    /// node id — other modules reference this when importing the composite.
    pub id: NodeId,
}

impl<'bump, S> CompositeDef<'bump, S> {
    /// Allocates a new `CompositeDef` into the bump arena, returning a reference.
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
    /// the field name (definition site in the value namespace).
    pub name: Ident<S>,
    /// the declared type of this field.
    pub ty: Type<'bump, S>,
    /// source location for the entire field declaration.
    pub span: S,
}

impl<'bump, S> CompositeField<'bump, S> {
    /// Constructs a new `CompositeField`.
    pub fn new(name: Ident<S>, ty: Type<'bump, S>, span: S) -> Self {
        CompositeField { name, ty, span }
    }
}

/// an item inside a composite body: a procedure or an actor.
#[derive(Debug, Clone)]
pub enum CompositeItem<'bump, S = SimpleSpan> {
    /// a member procedure of the composite.
    Proc(&'bump ProcDef<'bump, S>),
    /// an anonymous actor (state machine) member.
    Actor(&'bump ActorDef<'bump, S>),
}

/// an anonymous actor (state machine) definition inside a composite.
///
/// actors define a set of states and transitions between them. they have no
/// name of their own — they are always members of a [`CompositeDef`].
#[derive(Debug, Clone)]
pub struct ActorDef<'bump, S = SimpleSpan> {
    /// the ordered list of states in this actor.
    pub states: &'bump [ActorState<'bump, S>],
    /// source location for the entire actor definition.
    pub span: S,
}

impl<'bump, S> ActorDef<'bump, S> {
    /// Allocates a new `ActorDef` into the bump arena, returning a reference.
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
    /// whether this is the initial (entry) state of the actor.
    pub initial: bool,
    /// the state name (definition site in the state namespace).
    pub name: Ident<S>,
    /// the ordered list of transition rules from this state.
    pub transitions: &'bump [ActorTransition<'bump, S>],
    /// source location for the entire state declaration.
    pub span: S,
    /// node id for this state definition.
    pub id: NodeId,
}

impl<'bump, S> ActorState<'bump, S> {
    /// Constructs a new `ActorState`.
    pub fn new(
        initial: bool,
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
///
/// conceptually: `on condition => target do action`
#[derive(Debug, Clone)]
pub struct ActorTransition<'bump, S = SimpleSpan> {
    /// the target state name (resolved in the state namespace).
    pub target: Ident<S>,
    /// the event condition that triggers this transition (e.g. `sensor.active`).
    /// if `None`, the transition is unconditional.
    pub condition: Option<Expr<'bump, S>>,
    /// the action expression to execute during this transition (e.g. a block).
    /// if `None`, no action is taken.
    pub action: Option<Expr<'bump, S>>,
    /// source location for the entire transition rule.
    pub span: S,
}

impl<'bump, S> ActorTransition<'bump, S> {
    /// Constructs a new `ActorTransition`.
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
    /// the name being bound (definition site in the value namespace).
    pub name: Ident<S>,
    /// the kind of value bound (constant or initialization expression).
    pub value: BindingKind<'bump, S>,
    /// source location for the entire declaration.
    pub span: S,
    /// node id for this binding's definition site.
    pub id: NodeId,
}

impl<'bump, S> BindingDecl<'bump, S> {
    /// Allocates a new `BindingDecl` into the bump arena, returning a reference.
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

/// the right-hand side of a `new` instantiation expression.
#[derive(Debug, Clone)]
pub struct InitExpr<'bump, S = SimpleSpan> {
    /// the type being instantiated.
    pub ty: Type<'bump, S>,
    /// how the arguments are passed (positional or named).
    pub kind: InitKind<'bump, S>,
    /// source location for the entire initialization expression.
    pub span: S,
}

impl<'bump, S> InitExpr<'bump, S> {
    /// Constructs a new `InitExpr`.
    pub fn new(ty: Type<'bump, S>, kind: InitKind<'bump, S>, span: S) -> Self {
        InitExpr { ty, kind, span }
    }
}

/// how arguments are passed in a `new` instantiation.
#[derive(Debug, Clone)]
pub enum InitKind<'bump, S = SimpleSpan> {
    /// `new Type(expr1, expr2)` — positional arguments.
    Positional(&'bump [Expr<'bump, S>]),
    /// `new Type { field1: val1, field2: val2 }` — named field initializers.
    Named(&'bump [FieldInit<'bump, S>]),
}

/// a named field initializer inside `new Type { ... }`.
#[derive(Debug, Clone)]
pub struct FieldInit<'bump, S = SimpleSpan> {
    /// the field name being initialized.
    pub name: Ident<S>,
    /// the value assigned to this field.
    pub value: FieldValue<'bump, S>,
    /// source location for this field initializer.
    pub span: S,
}

impl<'bump, S> FieldInit<'bump, S> {
    /// Constructs a new `FieldInit`.
    pub fn new(name: Ident<S>, value: FieldValue<'bump, S>, span: S) -> Self {
        FieldInit { name, value, span }
    }
}

/// the value assigned to a field in a composite wiring expression.
///
/// this distinguishes between referencing an existing binding (a name)
/// and providing an inline `new` expression.
#[derive(Debug, Clone)]
pub enum FieldValue<'bump, S = SimpleSpan> {
    /// `field: existing_name` — references an existing binding by name
    /// (resolved in the value namespace).
    Ref(Ident<S>),
    /// `field: new Type(...)` — inline instantiation.
    Inline(InitExpr<'bump, S>),
}

/// a top-level item in a rail program.
///
/// programs are ordered sequences of items; the order matters for name
/// resolution (items are resolved in file order, top to bottom).
#[derive(Debug, Clone)]
pub enum ProgramItem<'bump, S = SimpleSpan> {
    /// a procedure definition.
    Proc(&'bump ProcDef<'bump, S>),
    /// a composite type definition.
    Composite(&'bump CompositeDef<'bump, S>),
    /// an import declaration.
    Import(&'bump ImportDecl<'bump, S>),
    /// a top-level binding (`let name = ...`).
    Binding(&'bump BindingDecl<'bump, S>),
    /// the startup block (executed once at boot).
    Startup(&'bump Block<'bump, S>),
}

/// the root of a parsed rail program.
///
/// a `Program` is just an ordered list of top-level items.
/// there is no `layout { }` wrapper — the file *is* the program.
#[derive(Debug, Clone)]
pub struct Program<'bump, S = SimpleSpan> {
    /// the ordered list of top-level items in the file.
    pub items: &'bump [ProgramItem<'bump, S>],
}

impl<'bump, S> Program<'bump, S> {
    /// Allocates a new `Program` into the bump arena, returning a reference.
    pub fn new(arena: &'bump Bump, items: &'bump [ProgramItem<'bump, S>]) -> &'bump Self {
        arena.alloc(Program { items })
    }
}

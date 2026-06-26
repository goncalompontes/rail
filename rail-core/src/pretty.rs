//! ast pretty printer with configurable indentation.
//!
//! the pretty printer maps the arena-allocated AST back to valid Rail source
//! text. the entry point is the [`Ast`] wrapper struct, which implements
//! [`fmt::Display`] by delegating to the [`DisplayWith`] trait.
//!
//! every AST node in [`crate::ast`] has a corresponding [`DisplayWith`]
//! implementation in this module. the printer respects indentation via
//! [`PrettyCtx`], which tracks the current nesting level.

use core::fmt;

use crate::ast::{
    ActorDef, ActorState, ActorTransition, BinaryOp, BindingDecl, BindingKind, Block, CompositeDef,
    CompositeField, CompositeItem, Expr, ExprKind, FieldInit, FieldValue, Ident, ImportDecl,
    InitExpr, InitKind, Literal, Param, PathIdent, ProcDef, Program, ProgramItem, Stmt, Type,
    UnaryOp,
};
use crate::interner::resolve;
use chumsky::span::SimpleSpan;

/// A formatting trait that passes a mutable context alongside the formatter.
///
/// this is the core trait for the pretty printer. unlike [`fmt::Display`],
/// `DisplayWith` carries a [`PrettyCtx`] that tracks indentation, enabling
/// nested types (blocks, composites) to format their children with proper
/// indentation without allocating intermediate strings.
pub trait DisplayWith {
    /// The context type used during formatting (typically [`PrettyCtx`]).
    type Ctx;

    /// Formats the value using the given formatter and context.
    ///
    /// # Errors
    /// Returns an error if the formatting operation fails (e.g., write errors).
    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut Self::Ctx) -> fmt::Result;
}

/// Formatting context that tracks indentation state.
///
/// passed by mutable reference through [`DisplayWith::fmt_with`] calls so
/// that nested formatting can increase the indent level and restore it.
pub struct PrettyCtx {
    /// current indentation level (number of indents from the left margin).
    indent: usize,
    /// number of spaces per indent level.
    indent_size: usize,
}

impl Default for PrettyCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl PrettyCtx {
    /// Creates a new `PrettyCtx` with default indentation (4 spaces, level 0).
    #[must_use]
    pub fn new() -> Self {
        PrettyCtx {
            indent: 0,
            indent_size: 4,
        }
    }

    /// Sets the number of spaces per indent level, returning self for chaining.
    #[must_use]
    pub fn with_indent_size(mut self, size: usize) -> Self {
        self.indent_size = size;
        self
    }

    /// Writes the current indentation (spaces) to the formatter.
    ///
    /// # Errors
    /// Returns an error if writing to the formatter fails.
    pub fn write_indent(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for _ in 0..self.indent * self.indent_size {
            f.write_str(" ")?;
        }
        Ok(())
    }

    /// Writes a newline followed by the current indentation.
    ///
    /// # Errors
    /// Returns an error if writing to the formatter fails.
    pub fn newline(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\n")?;
        self.write_indent(f)
    }

    /// Increases the indent level, executes `body`, then restores it.
    ///
    /// this is the core indentation helper — nesting a block increments the
    /// indent, formatting its children uses the deeper level, and after the
    /// block the previous level is restored automatically.
    ///
    /// # Errors
    /// Errors from `body` are propagated to the caller.
    pub fn nest<R>(
        &mut self,
        f: &mut fmt::Formatter<'_>,
        body: impl FnOnce(&mut Self, &mut fmt::Formatter<'_>) -> R,
    ) -> R {
        self.indent += 1;
        let r = body(self, f);
        self.indent -= 1;
        r
    }
}

/// Writes `items` separated by `", "`.
///
/// used for formatting argument lists, parameter lists, import selections, etc.
fn fmt_comma_separated<T: DisplayWith<Ctx = PrettyCtx>>(
    items: &[T],
    f: &mut fmt::Formatter<'_>,
    ctx: &mut PrettyCtx,
) -> fmt::Result {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            f.write_str(", ")?;
        }
        item.fmt_with(f, ctx)?;
    }
    Ok(())
}

/// A [`fmt::Display`] wrapper around a [`Program`].
///
/// this is the public entry point for pretty-printing:
///
/// ```ignore
/// println!("{}", Ast(&program));
/// ```
pub struct Ast<'a, 'bump>(pub &'a Program<'bump, SimpleSpan>);

impl fmt::Display for Ast<'_, '_> {
    /// Formats the program as valid Rail source text.
    ///
    /// creates a fresh [`PrettyCtx`] with default settings (4-space indent).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ctx = PrettyCtx::new();
        self.0.fmt_with(f, &mut ctx)
    }
}

/// Formats a [`BinaryOp`] as its source-text representation.
impl DisplayWith for BinaryOp {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            BinaryOp::Or => f.write_str("or"),
            BinaryOp::And => f.write_str("and"),
            BinaryOp::Eq => f.write_str("=="),
            BinaryOp::Ne => f.write_str("!="),
            BinaryOp::Lt => f.write_str("<"),
            BinaryOp::Gt => f.write_str(">"),
            BinaryOp::Le => f.write_str("<="),
            BinaryOp::Ge => f.write_str(">="),
            BinaryOp::Add => f.write_str("+"),
            BinaryOp::Sub => f.write_str("-"),
        }
    }
}

/// Formats a [`UnaryOp`] as its source-text representation.
impl DisplayWith for UnaryOp {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            UnaryOp::Not => f.write_str("not "),
            UnaryOp::Neg => f.write_str("-"),
        }
    }
}

/// Formats a [`Literal`] as its source-text representation.
impl DisplayWith for Literal {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            Literal::Int(n) => write!(f, "{n}"),
            Literal::Float(n) => write!(f, "{n}"),
            Literal::Bool(true) => f.write_str("true"),
            Literal::Bool(false) => f.write_str("false"),
            Literal::String(spur) => {
                let s = resolve(*spur);
                write!(f, "\"{s}\"")
            }
            Literal::Unit => f.write_str("Unit"),
        }
    }
}

/// Formats an [`Ident`] by resolving and writing its interned name.
impl<S> DisplayWith for Ident<S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, _ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str(resolve(self.name))
    }
}

/// Formats a [`PathIdent`] by joining its segments with `::`.
impl<S> DisplayWith for PathIdent<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        for (i, seg) in self.segments.iter().enumerate() {
            if i > 0 {
                f.write_str("::")?;
            }
            seg.fmt_with(f, ctx)?;
        }
        Ok(())
    }
}

/// Formats a [`Type`] by delegating to its [`PathIdent`].
impl<S> DisplayWith for Type<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.path.fmt_with(f, ctx)
    }
}

/// Formats an [`Expr`] by dispatching to its [`ExprKind`] variant.
impl<S> DisplayWith for Expr<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match &self.kind {
            ExprKind::Lit(lit) => lit.fmt_with(f, ctx),
            ExprKind::Path(path) => path.fmt_with(f, ctx),
            ExprKind::Block(block) => block.fmt_with(f, ctx),
            // postfix: receiver.field
            ExprKind::Field { receiver, name } => {
                receiver.fmt_with(f, ctx)?;
                write!(f, ".{}", resolve(*name))
            }
            // postfix: callee(args)
            ExprKind::Call { callee, args } => {
                callee.fmt_with(f, ctx)?;
                f.write_str("(")?;
                fmt_comma_separated(args, f, ctx)?;
                f.write_str(")")
            }
            // postfix: receiver.method(args)
            ExprKind::MethodCall {
                callee,
                method,
                args,
            } => {
                callee.fmt_with(f, ctx)?;
                write!(f, ".{}(", resolve(*method))?;
                fmt_comma_separated(args, f, ctx)?;
                f.write_str(")")
            }
            // infix: lhs op rhs
            ExprKind::Binary { lhs, rhs, op } => {
                lhs.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                op.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                rhs.fmt_with(f, ctx)
            }
            // prefix: op expr
            ExprKind::Unary { op, expr } => {
                op.fmt_with(f, ctx)?;
                expr.fmt_with(f, ctx)
            }
            // ternary-like: if cond then else
            ExprKind::If { cond, then, else_ } => {
                f.write_str("if ")?;
                cond.fmt_with(f, ctx)?;
                f.write_str(" ")?;
                then.fmt_with(f, ctx)?;
                if let Some(el) = else_ {
                    f.write_str(" else ")?;
                    el.fmt_with(f, ctx)?;
                }
                Ok(())
            }
            // grouping: (expr)
            ExprKind::Paren(inner) => {
                f.write_str("(")?;
                inner.fmt_with(f, ctx)?;
                f.write_str(")")
            }
        }
    }
}

/// Formats a [`Block`] as `{ stmt1; stmt2 }` with indented children.
impl<S> DisplayWith for Block<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("{")?;
        if self.stmts.is_empty() {
            return f.write_str(" }");
        }
        ctx.nest(f, |ctx, f| {
            for stmt in self.stmts {
                ctx.newline(f)?;
                stmt.fmt_with(f, ctx)?;
            }
            Ok(())
        })?;
        ctx.newline(f)?;
        f.write_str("}")
    }
}

/// Formats a [`Stmt`] by dispatching to its variant.
impl<S> DisplayWith for Stmt<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            Stmt::Expr(expr) => expr.fmt_with(f, ctx),
            Stmt::Block(block) => block.fmt_with(f, ctx),
            Stmt::Binding {
                name,
                value,
                span: _,
            } => {
                f.write_str("let ")?;
                name.fmt_with(f, ctx)?;
                f.write_str(" = ")?;
                value.fmt_with(f, ctx)
            }
        }
    }
}

/// Formats an [`ImportDecl`] as `import path::*` or `import path::{A, B}`.
impl<S> DisplayWith for ImportDecl<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            ImportDecl::Wildcard { path, span: _ } => {
                f.write_str("import ")?;
                path.fmt_with(f, ctx)?;
                f.write_str("::*")
            }
            ImportDecl::Selected { path, names } => {
                f.write_str("import ")?;
                path.fmt_with(f, ctx)?;
                f.write_str("::{")?;
                for (i, name) in names.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    f.write_str(resolve(*name))?;
                }
                f.write_str("}")
            }
        }
    }
}

/// Formats a [`Param`] as `name: Type`.
impl<S> DisplayWith for Param<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.name.fmt_with(f, ctx)?;
        f.write_str(": ")?;
        self.ty.fmt_with(f, ctx)
    }
}

/// Formats a [`ProcDef`] as `[pub] proc name(params) [-> RetType] { body }`.
impl<S> DisplayWith for ProcDef<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        if self.public {
            f.write_str("pub ")?;
        }
        f.write_str("proc ")?;
        self.name.fmt_with(f, ctx)?;
        f.write_str("(")?;
        fmt_comma_separated(self.params, f, ctx)?;
        f.write_str(")")?;
        if let Some(ret) = &self.ret_ty {
            f.write_str(" -> ")?;
            ret.fmt_with(f, ctx)?;
        }
        f.write_str(" ")?;
        self.body.fmt_with(f, ctx)
    }
}

/// Formats a [`CompositeDef`] as `composite Name { fields items }`.
impl<S> DisplayWith for CompositeDef<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("composite ")?;
        self.name.fmt_with(f, ctx)?;
        f.write_str(" {")?;
        if self.fields.is_empty() && self.items.is_empty() {
            return f.write_str(" }");
        }
        ctx.nest(f, |ctx, f| {
            for field in self.fields {
                ctx.newline(f)?;
                field.fmt_with(f, ctx)?;
            }
            // blank line separator between fields and items
            if !self.fields.is_empty() && !self.items.is_empty() {
                f.write_str("\n")?;
            }
            for item in self.items {
                ctx.newline(f)?;
                item.fmt_with(f, ctx)?;
            }
            Ok(())
        })?;
        ctx.newline(f)?;
        f.write_str("}")
    }
}

/// Formats a [`CompositeField`] as `name: Type`.
impl<S> DisplayWith for CompositeField<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.name.fmt_with(f, ctx)?;
        f.write_str(": ")?;
        self.ty.fmt_with(f, ctx)
    }
}

/// Formats a [`CompositeItem`] by dispatching to the underlying def.
impl<S> DisplayWith for CompositeItem<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            CompositeItem::Proc(proc_def) => proc_def.fmt_with(f, ctx),
            CompositeItem::Actor(actor) => actor.fmt_with(f, ctx),
        }
    }
}

/// Formats an [`ActorDef`] as `actor { states }`.
impl<S> DisplayWith for ActorDef<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("actor {")?;
        if self.states.is_empty() {
            return f.write_str(" }");
        }
        ctx.nest(f, |ctx, f| {
            for state in self.states {
                ctx.newline(f)?;
                state.fmt_with(f, ctx)?;
            }
            Ok(())
        })?;
        ctx.newline(f)?;
        f.write_str("}")
    }
}

/// Formats an [`ActorState`] as `[start] state Name { transitions }`.
impl<S> DisplayWith for ActorState<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        if self.initial {
            f.write_str("start ")?;
        }
        f.write_str("state ")?;
        self.name.fmt_with(f, ctx)?;
        if !self.transitions.is_empty() {
            ctx.nest(f, |ctx, f| {
                for trans in self.transitions {
                    ctx.newline(f)?;
                    trans.fmt_with(f, ctx)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

/// Formats an [`ActorTransition`] as `[on condition] => target [do action]`.
impl<S> DisplayWith for ActorTransition<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        if let Some(cond) = &self.condition {
            f.write_str("on ")?;
            cond.fmt_with(f, ctx)?;
            f.write_str(" ")?;
        }
        f.write_str("=> ")?;
        self.target.fmt_with(f, ctx)?;
        if let Some(action) = &self.action {
            f.write_str(" do ")?;
            action.fmt_with(f, ctx)?;
        }
        Ok(())
    }
}

/// Formats a [`BindingDecl`] as `let name = value`.
impl<S> DisplayWith for BindingDecl<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("let ")?;
        self.name.fmt_with(f, ctx)?;
        f.write_str(" = ")?;
        self.value.fmt_with(f, ctx)
    }
}

/// Formats a [`BindingKind`] as `const expr` or `new Type(...)`.
impl<S> DisplayWith for BindingKind<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            BindingKind::Const(expr) => {
                f.write_str("const ")?;
                expr.fmt_with(f, ctx)
            }
            BindingKind::Init(init) => init.fmt_with(f, ctx),
        }
    }
}

/// Formats an [`InitExpr`] as `new Type(args)`.
impl<S> DisplayWith for InitExpr<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        f.write_str("new ")?;
        self.ty.fmt_with(f, ctx)?;
        self.kind.fmt_with(f, ctx)
    }
}

/// Formats an [`InitKind`] as `(args)` or `{ field: val }`.
impl<S> DisplayWith for InitKind<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            InitKind::Positional(args) => {
                f.write_str("(")?;
                fmt_comma_separated(args, f, ctx)?;
                f.write_str(")")
            }
            InitKind::Named(fields) => {
                f.write_str(" {")?;
                for (i, field) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    f.write_str(" ")?;
                    field.fmt_with(f, ctx)?;
                }
                f.write_str(" }")
            }
        }
    }
}

/// Formats a [`FieldInit`] as `name: value`.
impl<S> DisplayWith for FieldInit<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        self.name.fmt_with(f, ctx)?;
        f.write_str(": ")?;
        self.value.fmt_with(f, ctx)
    }
}

/// Formats a [`FieldValue`] by dispatching to ref or inline.
impl<S> DisplayWith for FieldValue<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            FieldValue::Ref(ident) => ident.fmt_with(f, ctx),
            FieldValue::Inline(init) => init.fmt_with(f, ctx),
        }
    }
}

/// Formats a [`ProgramItem`] by dispatching to its variant.
impl<S> DisplayWith for ProgramItem<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        match self {
            ProgramItem::Proc(proc_def) => proc_def.fmt_with(f, ctx),
            ProgramItem::Composite(composite) => composite.fmt_with(f, ctx),
            ProgramItem::Import(import) => import.fmt_with(f, ctx),
            ProgramItem::Binding(binding) => binding.fmt_with(f, ctx),
            ProgramItem::Startup(block) => {
                f.write_str("startup ")?;
                block.fmt_with(f, ctx)
            }
        }
    }
}

/// Formats a [`Program`] as items separated by blank lines.
impl<S> DisplayWith for Program<'_, S> {
    type Ctx = PrettyCtx;

    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut PrettyCtx) -> fmt::Result {
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                f.write_str("\n\n")?;
            }
            item.fmt_with(f, ctx)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::f64;

    use bumpalo::Bump;

    use super::*;

    /// Helper: a zero-length span.
    fn s() -> SimpleSpan {
        (0..0).into()
    }

    /// Helper: a dummy [`NodeId`] for use in test AST construction.
    fn nid() -> crate::parser::NodeId {
        crate::parser::NodeId(0)
    }

    /// Helper: creates an [`Ident`] from a string slice.
    fn ident(name: &str) -> Ident<SimpleSpan> {
        Ident::new(crate::interner::intern(name), s(), nid())
    }

    /// Helper: creates a [`PathIdent`] from string segments.
    fn path_from<'bump>(arena: &'bump Bump, segments: &[&str]) -> PathIdent<'bump, SimpleSpan> {
        PathIdent::new(
            arena.alloc_slice_fill_iter(segments.iter().map(|&s| ident(s))),
            s(),
            nid(),
        )
    }

    /// Helper: allocates a [`Block`] into the arena.
    fn block<'bump>(
        arena: &'bump Bump,
        stmts: &[Stmt<'bump, SimpleSpan>],
    ) -> &'bump Block<'bump, SimpleSpan> {
        let slice = arena.alloc_slice_clone(stmts);
        Block::new(arena, slice)
    }

    /// Helper: creates an [`Expr`] with a given span and kind.
    fn expr<'a>(
        arena: &'a Bump,
        span: SimpleSpan,
        kind: ExprKind<'a, SimpleSpan>,
    ) -> Expr<'a, SimpleSpan> {
        Expr {
            kind: arena.alloc(kind),
            span,
            id: nid(),
        }
    }

    /// Helper: shorthand for [`expr`] with a zero span.
    fn es<'a>(arena: &'a Bump, kind: ExprKind<'a, SimpleSpan>) -> Expr<'a, SimpleSpan> {
        expr(arena, s(), kind)
    }

    /// Helper: allocates a [`Program`] from items.
    fn program<'bump>(
        arena: &'bump Bump,
        items: &[ProgramItem<'bump, SimpleSpan>],
    ) -> &'bump Program<'bump, SimpleSpan> {
        let slice = arena.alloc_slice_clone(items);
        Program::new(arena, slice)
    }

    /// Helper: asserts that a program formats to an exact string.
    fn assert_display_eq<'bump>(
        prog: &Program<'bump, SimpleSpan>,
        expected: &str,
    ) {
        assert_eq!(Ast(prog).to_string(), expected);
    }

    /// Helper: asserts that a program's formatted output contains a fragment.
    fn assert_display_contains<'bump>(
        prog: &Program<'bump, SimpleSpan>,
        fragment: &str,
    ) {
        assert!(Ast(prog).to_string().contains(fragment));
    }

    #[test]
    fn empty_program() {
        let arena = Bump::new();
        let prog = program(&arena, &[]);
        assert_eq!(Ast(prog).to_string(), "");
    }

    #[test]
    fn import_wildcard() {
        let arena = Bump::new();
        let import = ImportDecl::Wildcard {
            path: path_from(&arena, &["foo", "bar"]),
            span: s(),
        };
        let prog = program(&arena, &[ProgramItem::Import(&import)]);
        assert_eq!(Ast(prog).to_string(), "import foo::bar::*");
    }

    #[test]
    fn import_selected() {
        let arena = Bump::new();
        let names = arena
            .alloc_slice_fill_iter([crate::interner::intern("A"), crate::interner::intern("B")]);
        let import = ImportDecl::Selected {
            path: path_from(&arena, &["foo"]),
            names,
        };
        let prog = program(&arena, &[ProgramItem::Import(&import)]);
        assert_eq!(Ast(prog).to_string(), "import foo::{A, B}");
    }

    #[test]
    fn binding_const() {
        let arena = Bump::new();
        let prog = program(
            &arena,
            &[ProgramItem::Binding(BindingDecl::new(
                &arena,
                ident("x"),
                BindingKind::Const(ExprKind::literal(&arena, s(), Literal::Int(42), nid())),
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "let x = const 42");
    }

    #[test]
    fn binding_init_positional() {
        let arena = Bump::new();
        let init = InitExpr::new(
            Type::new(path_from(&arena, &["Sensor"]), nid()),
            InitKind::Positional(arena.alloc_slice_fill_iter([ExprKind::path(
                &arena,
                s(),
                path_from(&arena, &["pin"]),
                nid(),
            )])),
            s(),
        );
        let prog = program(
            &arena,
            &[ProgramItem::Binding(BindingDecl::new(
                &arena,
                ident("s"),
                BindingKind::Init(init),
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "let s = new Sensor(pin)");
    }

    #[test]
    fn binding_init_named() {
        let arena = Bump::new();
        let field = FieldInit::new(ident("pin"), FieldValue::Ref(ident("p")), s());
        let init = InitExpr::new(
            Type::new(path_from(&arena, &["Sensor"]), nid()),
            InitKind::Named(arena.alloc_slice_fill_iter([field])),
            s(),
        );
        let prog = program(
            &arena,
            &[ProgramItem::Binding(BindingDecl::new(
                &arena,
                ident("s"),
                BindingKind::Init(init),
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "let s = new Sensor { pin: p }");
    }

    #[test]
    fn proc_empty() {
        let arena = Bump::new();
        let b = block(&arena, &[]);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("foo"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "proc foo() { }");
    }

    #[test]
    fn proc_with_params() {
        let arena = Bump::new();
        let param = Param::new(
            ident("x"),
            Type::new(path_from(&arena, &["Int"]), nid()),
            s(),
        );
        let params = arena.alloc_slice_fill_iter([param]);
        let b = block(&arena, &[]);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("foo"),
                params,
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "proc foo(x: Int) { }");
    }

    #[test]
    fn proc_with_ret() {
        let arena = Bump::new();
        let b = block(&arena, &[]);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("foo"),
                &[],
                Some(Type::new(path_from(&arena, &["Bool"]), nid())),
                b,
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "proc foo() -> Bool { }");
    }

    #[test]
    fn pub_proc() {
        let arena = Bump::new();
        let b = block(&arena, &[]);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                true,
                Vec::new(),
                ident("foo"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "pub proc foo() { }");
    }

    #[test]
    fn proc_with_body() {
        let arena = Bump::new();
        let lit = es(&arena, ExprKind::Lit(Literal::Int(42)));
        let stmts = [Stmt::Expr(lit)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("foo"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "proc foo() {\n    42\n}");
    }

    #[test]
    fn literal_int() {
        let arena = Bump::new();
        let e = es(&arena, ExprKind::Lit(Literal::Int(42)));
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("42"));
    }

    #[test]
    fn method_call() {
        let arena = Bump::new();
        let receiver = es(&arena, ExprKind::Path(path_from(&arena, &["sensor"])));
        let call = es(
            &arena,
            ExprKind::MethodCall {
                callee: receiver,
                method: crate::interner::intern("active"),
                args: &[],
            },
        );
        let stmts = [Stmt::Expr(call)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("sensor.active()"));
    }

    #[test]
    fn field_access() {
        let arena = Bump::new();
        let receiver = es(&arena, ExprKind::Path(path_from(&arena, &["sensor"])));
        let e = es(
            &arena,
            ExprKind::Field {
                receiver,
                name: crate::interner::intern("active"),
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("sensor.active"));
    }

    #[test]
    fn binary_op() {
        let arena = Bump::new();
        let lhs = es(&arena, ExprKind::Path(path_from(&arena, &["a"])));
        let rhs = es(&arena, ExprKind::Path(path_from(&arena, &["b"])));
        let e = es(
            &arena,
            ExprKind::Binary {
                lhs,
                rhs,
                op: BinaryOp::Add,
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("a + b"));
    }

    #[test]
    fn unary_not() {
        let arena = Bump::new();
        let inner = es(&arena, ExprKind::Path(path_from(&arena, &["active"])));
        let e = es(
            &arena,
            ExprKind::Unary {
                op: UnaryOp::Not,
                expr: inner,
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("not active"));
    }

    #[test]
    fn unary_neg() {
        let arena = Bump::new();
        let inner = es(&arena, ExprKind::Lit(Literal::Int(42)));
        let e = es(
            &arena,
            ExprKind::Unary {
                op: UnaryOp::Neg,
                expr: inner,
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("-42"));
    }

    #[test]
    fn if_expression() {
        let arena = Bump::new();
        let cond = es(&arena, ExprKind::Path(path_from(&arena, &["cond"])));
        let then = es(&arena, ExprKind::Block(block(&arena, &[])));
        let else_ = es(&arena, ExprKind::Block(block(&arena, &[])));
        let e = es(
            &arena,
            ExprKind::If {
                cond,
                then,
                else_: Some(else_),
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("if cond { } else { }"));
    }

    #[test]
    fn empty_block() {
        let arena = Bump::new();
        let b = block(&arena, &[]);
        let e = es(&arena, ExprKind::Block(b));
        let stmts = [Stmt::Expr(e)];
        let b2 = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b2,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("{ }"));
    }

    #[test]
    fn paren_expression() {
        let arena = Bump::new();
        let inner = es(&arena, ExprKind::Path(path_from(&arena, &["x"])));
        let e = es(&arena, ExprKind::Paren(inner));
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("(x)"));
    }

    #[test]
    fn function_call() {
        let arena = Bump::new();
        let callee = es(&arena, ExprKind::Path(path_from(&arena, &["flash"])));
        let args_slice: &[Expr<SimpleSpan>] = {
            let item = es(&arena, ExprKind::Path(path_from(&arena, &["sig"])));
            arena.alloc_slice_fill_iter([item])
        };
        let e = es(
            &arena,
            ExprKind::Call {
                callee,
                args: args_slice,
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("flash(sig)"));
    }

    #[test]
    fn startup_block() {
        let arena = Bump::new();
        let lit = es(&arena, ExprKind::Lit(Literal::Int(1)));
        let stmts = [Stmt::Expr(lit)];
        let b = block(&arena, &stmts);
        let prog = program(&arena, &[ProgramItem::Startup(b)]);
        assert_eq!(Ast(prog).to_string(), "startup {\n    1\n}");
    }

    #[test]
    fn start_state() {
        let arena = Bump::new();
        let state = ActorState::new(true, ident("Idle"), &[], s(), nid());
        let comp = CompositeDef::new(
            &arena,
            ident("Foo"),
            &[],
            arena.alloc_slice_fill_iter([CompositeItem::Actor(ActorDef::new(
                &arena,
                arena.alloc_slice_fill_iter([state]),
                s(),
            ))]),
            s(),
            nid(),
        );
        let prog = program(&arena, &[ProgramItem::Composite(comp)]);
        assert!(Ast(prog).to_string().contains("start state Idle"));
    }

    #[test]
    fn transition_basic() {
        let arena = Bump::new();
        let cond = es(
            &arena,
            ExprKind::Path(path_from(&arena, &["sensor", "active"])),
        );
        let trans = ActorTransition::new(ident("Warning"), Some(cond), None, s());
        let state = ActorState::new(
            true,
            ident("Idle"),
            arena.alloc_slice_fill_iter([trans]),
            s(),
            nid(),
        );
        let comp = CompositeDef::new(
            &arena,
            ident("Foo"),
            &[],
            arena.alloc_slice_fill_iter([CompositeItem::Actor(ActorDef::new(
                &arena,
                arena.alloc_slice_fill_iter([state]),
                s(),
            ))]),
            s(),
            nid(),
        );
        let prog = program(&arena, &[ProgramItem::Composite(comp)]);
        assert!(
            Ast(prog)
                .to_string()
                .contains("on sensor::active => Warning")
        );
    }

    #[test]
    fn transition_with_do() {
        let arena = Bump::new();
        let cond = es(
            &arena,
            ExprKind::Path(path_from(&arena, &["sensor", "active"])),
        );
        let action = es(&arena, ExprKind::Block(block(&arena, &[])));
        let trans = ActorTransition::new(ident("Warning"), Some(cond), Some(action), s());
        let state = ActorState::new(
            true,
            ident("Idle"),
            arena.alloc_slice_fill_iter([trans]),
            s(),
            nid(),
        );
        let comp = CompositeDef::new(
            &arena,
            ident("Foo"),
            &[],
            arena.alloc_slice_fill_iter([CompositeItem::Actor(ActorDef::new(
                &arena,
                arena.alloc_slice_fill_iter([state]),
                s(),
            ))]),
            s(),
            nid(),
        );
        let prog = program(&arena, &[ProgramItem::Composite(comp)]);
        assert!(Ast(prog).to_string().contains("do { }"));
    }

    #[test]
    fn transition_no_condition() {
        let arena = Bump::new();
        let trans = ActorTransition::new(ident("Warning"), None, None, s());
        let state = ActorState::new(
            true,
            ident("Idle"),
            arena.alloc_slice_fill_iter([trans]),
            s(),
            nid(),
        );
        let comp = CompositeDef::new(
            &arena,
            ident("Foo"),
            &[],
            arena.alloc_slice_fill_iter([CompositeItem::Actor(ActorDef::new(
                &arena,
                arena.alloc_slice_fill_iter([state]),
                s(),
            ))]),
            s(),
            nid(),
        );
        let prog = program(&arena, &[ProgramItem::Composite(comp)]);
        assert!(Ast(prog).to_string().contains("=> Warning"));
        assert!(!Ast(prog).to_string().contains("on"));
    }

    #[test]
    fn composite_basic() {
        let arena = Bump::new();
        let field = CompositeField::new(
            ident("signal"),
            Type::new(path_from(&arena, &["Signal"]), nid()),
            s(),
        );
        let comp = CompositeDef::new(
            &arena,
            ident("Crossing"),
            arena.alloc_slice_fill_iter([field]),
            arena.alloc_slice_fill_iter([CompositeItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("open"),
                &[],
                None,
                block(&arena, &[]),
                s(),
                nid(),
            ))]),
            s(),
            nid(),
        );
        let prog = program(&arena, &[ProgramItem::Composite(comp)]);
        assert!(Ast(prog).to_string().starts_with("composite Crossing {"));
        assert_display_contains(prog, "signal: Signal");
        assert_display_contains(prog, "proc open() { }");
    }

    #[test]
    fn multiple_items() {
        let arena = Bump::new();
        let prog = program(
            &arena,
            &[
                ProgramItem::Proc(ProcDef::new(
                    &arena,
                    false,
                    Vec::new(),
                    ident("foo"),
                    &[],
                    None,
                    block(&arena, &[]),
                    s(),
                    nid(),
                )),
                ProgramItem::Binding(BindingDecl::new(
                    &arena,
                    ident("x"),
                    BindingKind::Const(ExprKind::literal(&arena, s(), Literal::Int(1), nid())),
                    s(),
                    nid(),
                )),
            ],
        );
        assert_display_eq(prog, "proc foo() { }\n\nlet x = const 1");
    }

    #[test]
    fn string_literal() {
        let arena = Bump::new();
        let s_val = crate::interner::intern("hello");
        let e = es(&arena, ExprKind::Lit(Literal::String(s_val)));
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_display_contains(prog, "\"hello\"");
    }

    #[test]
    fn bool_literal() {
        let arena = Bump::new();
        let e = es(&arena, ExprKind::Lit(Literal::Bool(true)));
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_display_contains(prog, "true");
    }

    #[test]
    fn float_literal() {
        let arena = Bump::new();
        let e = es(&arena, ExprKind::Lit(Literal::Float(f64::consts::PI)));
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                false,
                Vec::new(),
                ident("f"),
                &[],
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_display_contains(prog, "3.14");
    }
}

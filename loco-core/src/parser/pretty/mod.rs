//! AST pretty printer — renders parsed programs back to source text.
use core::fmt;

use crate::parser::ast::Program;
use chumsky::span::SimpleSpan;

mod decl;
mod expr;
mod stmt;

pub trait DisplayWith {
    type Ctx;
    /// Formats the value using the given formatter and context.
    ///
    /// # Errors
    /// Returns an error if the formatting operation fails (e.g., write errors).
    fn fmt_with(&self, f: &mut fmt::Formatter<'_>, ctx: &mut Self::Ctx) -> fmt::Result;
}

#[derive(Debug, Default)]
pub struct PrettyCtx {
    indent: usize,
    indent_size: usize,
}

impl PrettyCtx {
    #[must_use]
    pub fn new() -> Self {
        PrettyCtx {
            indent: 0,
            indent_size: 4,
        }
    }

    #[must_use]
    pub fn with_indent_size(mut self, size: usize) -> Self {
        self.indent_size = size;
        self
    }

    /// Writes the current indentation level to the formatter.
    ///
    /// # Errors
    /// Returns an error if writing to the formatter fails.
    pub fn write_indent(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for _ in 0..self.indent * self.indent_size {
            f.write_str(" ")?;
        }
        Ok(())
    }

    /// Writes a newline followed by indentation.
    ///
    /// # Errors
    /// Returns an error if writing to the formatter fails.
    pub fn newline(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\n")?;
        self.write_indent(f)
    }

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

#[derive(Debug)]
pub struct Ast<'a, 'bump>(pub &'a Program<'bump, SimpleSpan>);

impl fmt::Display for Ast<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ctx = PrettyCtx::new();
        self.0.fmt_with(f, &mut ctx)
    }
}

#[cfg(test)]
mod tests {
    use std::f64;

    use bumpalo::Bump;
    use chumsky::span::SimpleSpan;

    use super::*;
    use crate::parser::ast::{
        ActorDef, ActorState, ActorTransition, BinaryOp, BindingDecl, BindingKind, Block,
        CompositeDef, CompositeField, CompositeItem, Expr, ExprKind, FieldInit, FieldValue, Ident,
        ImportDecl, InitExpr, InitKind, InitialState, Literal, Param, PathIdent, ProcDef, Program,
        ProgramItem, Stmt, Type, UnaryOp, Visibility,
    };

    fn s() -> SimpleSpan {
        (0..0).into()
    }

    fn nid() -> crate::parser::NodeId {
        crate::parser::NodeId::from_u32(0)
    }

    fn ident(name: &str) -> Ident<SimpleSpan> {
        Ident::new(crate::shared::interner::intern(name), s(), nid())
    }

    fn path_from<'bump>(arena: &'bump Bump, segments: &[&str]) -> PathIdent<'bump, SimpleSpan> {
        PathIdent::new(
            arena.alloc_slice_fill_iter(segments.iter().map(|&s| ident(s))),
            s(),
            nid(),
        )
    }

    fn block<'bump>(
        arena: &'bump Bump,
        stmts: &[Stmt<'bump, SimpleSpan>],
    ) -> &'bump Block<'bump, SimpleSpan> {
        let slice = arena.alloc_slice_clone(stmts);
        Block::new(arena, slice, None)
    }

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

    fn es<'a>(arena: &'a Bump, kind: ExprKind<'a, SimpleSpan>) -> Expr<'a, SimpleSpan> {
        expr(arena, s(), kind)
    }

    fn program<'bump>(
        arena: &'bump Bump,
        items: &[ProgramItem<'bump, SimpleSpan>],
    ) -> &'bump Program<'bump, SimpleSpan> {
        let slice = arena.alloc_slice_clone(items);
        Program::new(arena, slice)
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
            .alloc_slice_fill_iter([crate::shared::interner::intern("A"), crate::shared::interner::intern("B")]);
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
    fn binding_init_named_expr() {
        let arena = Bump::new();
        let field = FieldInit::new(
            ident("pin"),
            FieldValue::Ref(ident("sensor_pin")),
            s(),
        );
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
        assert_eq!(Ast(prog).to_string(), "let s = new Sensor { pin: sensor_pin }");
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
                Visibility::Private,
                ident("foo"),
                &[],
                None,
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
                Visibility::Private,
                ident("foo"),
                params,
                None,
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
                Visibility::Private,
                ident("foo"),
                &[],
                Some(Type::new(path_from(&arena, &["Bool"]), nid())),
                None,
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
                Visibility::Public,
                ident("foo"),
                &[],
                None,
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
                Visibility::Private,
                ident("foo"),
                &[],
                None,
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert_eq!(Ast(prog).to_string(), "proc foo() {\n    42;\n}");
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                proc: receiver,
                method: crate::shared::interner::intern("active"),
                args: &[],
            },
        );
        let stmts = [Stmt::Expr(call)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                name: crate::shared::interner::intern("active"),
            },
        );
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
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
        assert_eq!(Ast(prog).to_string(), "startup {\n    1;\n}");
    }

    #[test]
    fn start_state() {
        let arena = Bump::new();
        let state = ActorState::new(InitialState::Yes, ident("Idle"), &[], s(), nid());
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
            InitialState::Yes,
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
            InitialState::Yes,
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
            InitialState::Yes,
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
                Visibility::Private,
                ident("open"),
                &[],
                None,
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
        assert!(Ast(prog).to_string().contains("signal: Signal"));
        assert!(Ast(prog).to_string().contains("proc open() { }"));
    }

    #[test]
    fn multiple_items() {
        let arena = Bump::new();
        let prog = program(
            &arena,
            &[
                ProgramItem::Proc(ProcDef::new(
                    &arena,
                    Visibility::Private,
                    ident("foo"),
                    &[],
                    None,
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
        assert_eq!(Ast(prog).to_string(), "proc foo() { }\n\nlet x = const 1");
    }

    #[test]
    fn string_literal() {
        let arena = Bump::new();
        let s_val = crate::shared::interner::intern("hello");
        let e = es(&arena, ExprKind::Lit(Literal::String(s_val)));
        let stmts = [Stmt::Expr(e)];
        let b = block(&arena, &stmts);
        let prog = program(
            &arena,
            &[ProgramItem::Proc(ProcDef::new(
                &arena,
                Visibility::Private,
                ident("f"),
                &[],
                None,
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("\"hello\""));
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("true"));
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
                Visibility::Private,
                ident("f"),
                &[],
                None,
                None,
                b,
                s(),
                nid(),
            ))],
        );
        assert!(Ast(prog).to_string().contains("3.14"));
    }

    // ── Round-trip tests (parse -> print -> reparse -> print) ──────────
    //
    // COMPILER_REVIEW.md §1.7/§1.8: the pretty-printer previously dropped
    // every block's tail expression and omitted the required `;` after
    // plain statements/bindings. These tests parse real source text (not
    // hand-built AST) and check the printer reaches a fixed point after
    // one reparse — comparing the two *printed* strings rather than the
    // printed string to the original source, since formatting legitimately
    // differs from source. A fixed-point mismatch is exactly what catches
    // the "compounding" bug where a missing `;` gets silently reclassified
    // as a block's tail on reparse, dropping the value a second time.

    fn parse_source(src: &str) -> &'static Program<'static, SimpleSpan> {
        use crate::parser::{lexer, ParseState};
        use chumsky::Parser;

        // Leak the arena so the parsed tree can outlive this function —
        // fine for tests, which run once and exit.
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let stream = lexer::token_stream(src);
        let mut state = ParseState::new(arena);
        crate::parser::combinator::program::program_parser()
            .parse_with_state(stream, &mut state)
            .into_result()
            .unwrap_or_else(|errs| panic!("parse failed for {src:?}: {errs:?}"))
    }

    fn assert_round_trips(src: &str) {
        let prog1 = parse_source(src);
        let printed = Ast(prog1).to_string();
        let prog2 = parse_source(&printed);
        let reprinted = Ast(prog2).to_string();
        assert_eq!(
            printed, reprinted,
            "not idempotent after one round-trip for source: {src:?}"
        );
    }

    #[test]
    fn round_trip_tail_expr() {
        assert_round_trips("proc f() { let x = 1; x }");
    }

    #[test]
    fn round_trip_bare_tail_no_stmts() {
        assert_round_trips("proc f() { 42 }");
    }

    #[test]
    fn round_trip_two_statements() {
        assert_round_trips("proc f() { 42; true; }");
    }

    #[test]
    fn round_trip_binding_statements() {
        assert_round_trips("proc f() { let x = 1; let y = 2; }");
    }

    #[test]
    fn round_trip_single_statement_compounding_case() {
        assert_round_trips("proc f() { 42; }");
    }

    #[test]
    fn round_trip_mixed_statements_and_tail() {
        assert_round_trips("proc f() { let x = 1; launch g(); x + 1 }");
    }

    #[test]
    fn round_trip_empty_block_control() {
        assert_round_trips("proc f() { }");
    }
}

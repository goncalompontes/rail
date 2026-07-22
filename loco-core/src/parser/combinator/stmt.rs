//! Parser for statements.

use chumsky::{
    IterParser, Parser,
    input::ValueInput,
    primitive::{choice, just},
    recursive::recursive,
    span::SimpleSpan,
};

use crate::{
    parser::ast::{Block, Expr, ExprKind, Stmt},
    parser::lexer::Token,
};

use super::expr::{ident_parser, path_expr_parser};
use super::util::{braced, comma_list, parenthesized};
use super::{BoxedParser, Extra, MapExtra};

// ── Block parser (expr-dependent, uses recursive for nested blocks) ─

pub(super) fn block_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump Block<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    let stmt_parser = recursive(|stmt| {
        let let_binding = just(Token::Let)
            .ignore_then(ident_parser())
            .then_ignore(just(Token::Equals))
            .then(expr_parser.clone())
            .then_ignore(just(Token::Semicolon))
            .map_with(
                |(name, value), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    Stmt::Binding {
                        name,
                        value,
                        span: e.span(),
                    }
                },
            );

        let launch_stmt = just(Token::Launch)
            .ignore_then(path_expr_parser())
            .then(parenthesized(comma_list(expr_parser.clone())))
            .then_ignore(just(Token::Semicolon))
            .map_with(
                |(callee, args), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let arena = e.state().arena;
                    let args = arena.alloc_slice_clone(&args);
                    let call = ExprKind::call(arena, e.span(), callee, args, e.state().next_id());
                    Stmt::Launch { call, span: e.span() }
                },
            );

        // fork callee(args);
        let fork_stmt = just(Token::Fork)
            .ignore_then(path_expr_parser())
            .then(parenthesized(comma_list(expr_parser.clone())))
            .then_ignore(just(Token::Semicolon))
            .map_with(
                |(callee, args), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let arena = e.state().arena;
                    let args = arena.alloc_slice_clone(&args);
                    let call = ExprKind::call(arena, e.span(), callee, args, e.state().next_id());
                    Stmt::Fork { call, span: e.span() }
                },
            );

        // send loco_expr call_expr;
        let send_stmt = just(Token::Send)
            .ignore_then(expr_parser.clone())  // loco expression
            .then(path_expr_parser())          // callee path
            .then(parenthesized(comma_list(expr_parser.clone())))
            .then_ignore(just(Token::Semicolon))
            .map_with(
                |((loco, callee), args), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let arena = e.state().arena;
                    let args = arena.alloc_slice_clone(&args);
                    let call = ExprKind::call(arena, e.span(), callee, args, e.state().next_id());
                    Stmt::Send { loco, call, span: e.span() }
                },
            );

    // Same shape as the outer `Block: { stmt* tail? }` grammar (see
    // below) — a nested block statement needs its own tail slot too,
    // otherwise a block used as a non-final statement (e.g. `{ 42 } true;`)
    // can never carry a value-producing last line.
    let nested_block = braced(
        stmt.clone()
            .repeated()
            .collect::<Vec<_>>()
            .then(expr_parser.clone().or_not()),
    )
    .map_with(
        |(stmts, tail), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let arena = e.state().arena;
            Stmt::Block(Block::new(arena, arena.alloc_slice_clone(&stmts), tail))
        },
    );

    let expr_stmt = expr_parser
        .clone()
        .then_ignore(just(Token::Semicolon))
        .map(Stmt::Expr);

    choice((fork_stmt, send_stmt, launch_stmt, let_binding, nested_block, expr_stmt))
})
.boxed();

    // Block: { stmt* tail? }
    // Statements end with semicolons. The tail is a bare expression without one.
    braced(
        stmt_parser
            .repeated()
            .collect::<Vec<_>>()
            .then(expr_parser.clone().or_not()),
    )
    .map_with(
        |(stmts, tail), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let arena = e.state().arena;
            Block::new(arena, arena.alloc_slice_clone(&stmts), tail)
        },
    )
    .boxed()
}

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use chumsky::Parser;

    use crate::{
        parser::ast::{BinaryOp, Block, ExprKind, Literal, Stmt},
        parser::lexer::lex,
        parser::ParseState,
        parser::combinator::expr::pratt_parser,
    };

    use super::block_parser;

    fn parse_block_ok(source: &str, f: impl FnOnce(&Block<'_, chumsky::span::SimpleSpan>, &Bump)) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();

        let parser = block_parser(pratt_parser());
        let mut state = ParseState::new(&arena);

        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();

        let block = result.unwrap_or_else(|e| panic!("parse failed for {source:?}: {e:?}"));
        f(block, &arena);
    }

    fn parse_expect_err(source: &str) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();

        let parser = block_parser(pratt_parser());
        let mut state = ParseState::new(&arena);

        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();

        assert!(result.is_err(), "expected parse error for: {source}");
    }

    // ── Basic block structure ─────────────────────────────────

    #[test]
    fn empty_block() {
        parse_block_ok("{ }", |block, _| assert!(block.stmts.is_empty()));
    }

    #[test]
    fn empty_block_no_spaces() {
        parse_block_ok("{}", |block, _| assert!(block.stmts.is_empty()));
    }

    #[test]
    fn single_expr_stmt() {
        parse_block_ok("{ 42; }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            assert!(
                matches!(&block.stmts[0], Stmt::Expr(e) if matches!(&e.kind, ExprKind::Lit(Literal::Int(42))))
            );
        });
    }

    #[test]
    fn multiple_expr_stmts() {
        parse_block_ok("{ 42; true; }", |block, _| {
            assert_eq!(block.stmts.len(), 2);
            assert!(
                matches!(&block.stmts[0], Stmt::Expr(e) if matches!(&e.kind, ExprKind::Lit(Literal::Int(42))))
            );
            assert!(
                matches!(&block.stmts[1], Stmt::Expr(e) if matches!(&e.kind, ExprKind::Lit(Literal::Bool(true))))
            );
        });
    }

    #[test]
    fn let_binding() {
        parse_block_ok("{ let x = 42; }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            match &block.stmts[0] {
                Stmt::Binding { name, value, .. } => {
                    assert_eq!(crate::shared::interner::resolve(name.name), "x");
                    assert!(matches!(&value.kind, ExprKind::Lit(Literal::Int(42))));
                }
                _ => panic!("expected Binding"),
            }
        });
    }

    #[test]
    fn let_binding_with_expr() {
        parse_block_ok("{ let x = a + b; }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            match &block.stmts[0] {
                Stmt::Binding { value, .. } => {
                    assert!(matches!(
                        &value.kind,
                        ExprKind::Binary {
                            op: BinaryOp::Add,
                            ..
                        }
                    ));
                }
                _ => panic!("expected Binding"),
            }
        });
    }

    #[test]
    fn nested_block() {
        parse_block_ok("{ { } }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            assert!(matches!(&block.stmts[0], Stmt::Block(b) if b.stmts.is_empty()));
        });
    }

    /// §1.2 regression: a nested block statement (not the enclosing
    /// block's own tail) must be able to carry its own tail value —
    /// previously `nested_block` hardcoded `tail: None`, so `{ 42 } true;`
    /// failed to parse at all.
    #[test]
    fn nested_block_with_tail_then_another_statement() {
        parse_block_ok("{ { 42 } true; }", |block, _| {
            assert_eq!(block.stmts.len(), 2, "expected 2 statements, got {:?}", block.stmts);
            match &block.stmts[0] {
                Stmt::Block(b) => {
                    assert!(b.stmts.is_empty());
                    let tail = b.tail.as_ref().unwrap_or_else(|| panic!("expected inner block to have a tail, got {:?}", b.tail));
                    assert!(
                        matches!(*tail.kind, ExprKind::Lit(Literal::Int(42))),
                        "expected inner block's tail to be 42, got {:?}",
                        tail.kind
                    );
                }
                other => panic!("expected Stmt::Block, got {other:?}"),
            }
            match &block.stmts[1] {
                Stmt::Expr(e) => assert!(
                    matches!(*e.kind, ExprKind::Lit(Literal::Bool(true))),
                    "expected second statement to be `true;`, got {:?}",
                    e.kind
                ),
                other => panic!("expected Stmt::Expr, got {other:?}"),
            }
        });
    }

    #[test]
    fn mixed_let_and_expr() {
        parse_block_ok("{ let x = 42; foo(x); }", |block, _| {
            assert_eq!(block.stmts.len(), 2);
            assert!(matches!(&block.stmts[0], Stmt::Binding { .. }));
            assert!(matches!(&block.stmts[1], Stmt::Expr(_)));
        });
    }

    #[test]
    fn binary_op_not_split() {
        parse_block_ok("{ a + b; }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            match &block.stmts[0] {
                Stmt::Expr(e) => {
                    assert!(matches!(
                        &e.kind,
                        ExprKind::Binary {
                            op: BinaryOp::Add,
                            ..
                        }
                    ));
                }
                _ => panic!("expected Expr with Binary"),
            }
        });
    }

    // ── Block in expression position ──────────────────────────

    #[test]
    fn let_with_block_expr() {
        parse_block_ok("{ let x = { 42; }; }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            match &block.stmts[0] {
                Stmt::Binding { value, .. } => {
                    assert!(matches!(&value.kind, ExprKind::Block(b) if b.stmts.len() == 1));
                }
                _ => panic!("expected Binding with block value"),
            }
        });
    }

    // ── Launch statements ──────────────────────────────────────

    #[test]
    fn launch_stmt_basic() {
        parse_block_ok("{ launch foo(); }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            assert!(matches!(&block.stmts[0], Stmt::Launch { .. }));
        });
    }

    #[test]
    fn launch_with_args() {
        parse_block_ok("{ launch foo(1, true); }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            match &block.stmts[0] {
                Stmt::Launch { call, .. } => {
                    if let ExprKind::Call { args, .. } = &call.kind {
                        assert_eq!(args.len(), 2);
                    } else {
                        panic!("expected Call expression inside Launch");
                    }
                }
                _ => panic!("expected Launch"),
            }
        });
    }

    #[test]
    fn launch_no_semicolon_err() {
        parse_expect_err("{ launch foo() }");
    }

    #[test]
    fn launch_missing_parens_err() {
        parse_expect_err("{ launch foo; }");
    }

    // ── Fork statements ───────────────────────────────────────

    #[test]
    fn fork_stmt_basic() {
        parse_block_ok("{ fork foo(); }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            assert!(matches!(&block.stmts[0], Stmt::Fork { .. }));
        });
    }

    #[test]
    fn fork_with_args() {
        parse_block_ok("{ fork foo(1, true); }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            match &block.stmts[0] {
                Stmt::Fork { call, .. } => {
                    if let ExprKind::Call { args, .. } = &call.kind {
                        assert_eq!(args.len(), 2);
                    } else {
                        panic!("expected Call expression inside Fork");
                    }
                }
                _ => panic!("expected Fork"),
            }
        });
    }

    #[test]
    fn fork_no_semicolon_err() {
        parse_expect_err("{ fork foo() }");
    }

    // ── Send statements ───────────────────────────────────────

    #[test]
    fn send_stmt_basic() {
        parse_block_ok("{ send loco foo(); }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            assert!(matches!(&block.stmts[0], Stmt::Send { .. }));
        });
    }

    #[test]
    fn send_explicit_addr() {
        parse_block_ok("{ send 42 foo(); }", |block, _| {
            assert_eq!(block.stmts.len(), 1);
            assert!(matches!(&block.stmts[0], Stmt::Send { .. }));
        });
    }

    #[test]
    fn send_no_semicolon_err() {
        parse_expect_err("{ send loco foo() }");
    }

    // ── Error cases ───────────────────────────────────────────

    #[test]
    fn block_tail_expr() {
        parse_block_ok("{ 42 }", |block, _| {
            assert!(block.stmts.is_empty());
            assert!(block.tail.is_some());
            if let Some(tail) = &block.tail {
                assert!(matches!(&tail.kind, ExprKind::Lit(Literal::Int(42))));
            }
        });
    }

    #[test]
    fn empty_source() {
        parse_expect_err("");
    }

    #[test]
    fn missing_close_brace() {
        parse_expect_err("{ 42; ");
    }

    #[test]
    fn invalid_stmt() {
        parse_expect_err("{ @; }");
    }
}

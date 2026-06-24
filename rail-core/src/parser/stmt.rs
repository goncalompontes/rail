use chumsky::{
    IterParser, Parser,
    input::ValueInput,
    primitive::{choice, just},
    recursive::recursive,
    span::SimpleSpan,
};

use crate::{
    ast::{Block, Expr, Stmt},
    lexer::Token,
};

use super::expr::ident_parser;
use super::{BoxedParser, Extra, MapExtra};

// ── Block parser (expr-dependent, uses recursive for nested blocks) ─

pub(super) fn block_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump Block<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    let stmt_parser = recursive(|stmt| {
        let let_binding = just(Token::Let)
            .ignore_then(ident_parser())
            .then_ignore(just(Token::Equals))
            .then(expr_parser.clone())
            .then_ignore(just(Token::Semicolon))
            .map_with(
                |(name, value), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    Stmt::Binding {
                        name,
                        value,
                        span: e.span(),
                    }
                },
            );

        let nested_block = just(Token::LeftBrace)
            .ignore_then(stmt.clone().repeated().collect::<Vec<_>>())
            .then_ignore(just(Token::RightBrace))
            .map_with(
                |stmts, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let arena = e.state().arena;
                    Stmt::Block(Block::new(arena, arena.alloc_slice_clone(&stmts)))
                },
            );

        let expr_stmt = expr_parser
            .clone()
            .then_ignore(just(Token::Semicolon))
            .map(Stmt::Expr);

        choice((let_binding, nested_block, expr_stmt))
    })
    .boxed();

    just(Token::LeftBrace)
        .ignore_then(stmt_parser.repeated().collect::<Vec<_>>())
        .then_ignore(just(Token::RightBrace))
        .map_with(
            |stmts, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                Block::new(arena, arena.alloc_slice_clone(&stmts))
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
        ast::{BinaryOp, Block, ExprKind, Literal, Stmt},
        lexer::lex,
        parser::ParseState,
        parser::expr::pratt_parser,
    };

    use super::block_parser;

    fn parse_block_ok(source: &str, f: impl FnOnce(&Block<'_>, &Bump)) {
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
                    assert_eq!(crate::interner::resolve(name.name), "x");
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

    // ── Error cases ───────────────────────────────────────────

    #[test]
    fn missing_semicolon() {
        parse_expect_err("{ 42 }");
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

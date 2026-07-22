//! Parser for expressions.

use chumsky::{
    IterParser, Parser,
    input::ValueInput,
    pratt::{infix, left},
    primitive::{choice, empty, just},
    recursive::recursive,
    select,
    span::SimpleSpan,
};

use lasso::Spur;

use crate::{
    parser::ast::{BinaryOp, Expr, ExprKind, Ident, Literal, PathIdent, UnaryOp},
    shared::interner::intern,
    parser::lexer::Token,
};

use super::stmt::block_parser;
use super::util::parenthesized;
use super::{BoxedParser, Extra, MapExtra};
use bumpalo::collections::Vec as BumpVec; // +alias

// ── Literal ──────────────────────────────────────────────────

pub(super) fn literal_parser<'tok, 'src, 'bump, I, Ctx>()
-> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    #[allow(clippy::cast_possible_wrap)]
    let int = select! { Token::Int(n) => n as i64 }.map_with(
        |n, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Int(n), id)
        },
    );

    let true_ =
        just(Token::True).map_with(|_, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Bool(true), id)
        });

    let false_ =
        just(Token::False).map_with(|_, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Bool(false), id)
        });

    let string = select! { Token::String(s) => s }.map_with(
        |s, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::String(intern(s)), id)
        },
    );

    let char = select! { Token::Char(c) => c }.map_with(
        |c, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Char(c), id)
        },
    );

    int.or(true_).or(false_).or(string).or(char).boxed()
}

// ── Identifier ───────────────────────────────────────────────

pub(super) fn ident_parser<'tok, 'src, 'bump, I, Ctx>() -> BoxedParser<'tok, 'src, 'bump, I, Ident<SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    select! { Token::Ident(name) => name }
        .map_with(
            |name, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| Ident {
                name: intern(name),
                span: e.span(),
                id: e.state().next_id(),
            },
        )
        .boxed()
}

// ── Path ─────────────────────────────────────────────────────

pub(super) fn path_expr_parser<'tok, 'src, 'bump, I, Ctx>()
-> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    ident_parser()
        .map_with(
            |first, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let mut v = BumpVec::new_in(e.state().arena);
                v.push(first);
                v
            },
        )
        .foldl_with(
            just(Token::PathSep).ignore_then(ident_parser()).repeated(),
            |mut vec, seg, _| {
                vec.push(seg);
                vec
            },
        )
        .map_with(
            |segs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let span = e.span();
                let segs = segs.into_bump_slice();
                let id = e.state().next_id();
                let path = PathIdent::new(segs, span, id);
                let expr_id = e.state().next_id();
                ExprKind::path(e.state().arena, span, path, expr_id)
            },
        )
        .boxed()
}

// ── Atom (expr-dependent) ────────────────────────────────────

fn atom_parser_inner<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    let group = parenthesized(expr_parser.clone()).map_with(
        |inner, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let id = e.state().next_id();
            ExprKind::paren(e.state().arena, e.span(), inner, id)
        },
    );

    let if_expr = just(Token::If)
        .ignore_then(expr_parser.clone())
        .then(expr_parser.clone())
        .then(just(Token::Else).ignore_then(expr_parser.clone()).or_not())
        .map_with(
            |((cond, then_expr), else_expr), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let id = e.state().next_id();
                ExprKind::if_expr(e.state().arena, e.span(), cond, then_expr, else_expr, id)
            },
        );

    let block = block_parser(expr_parser).map_with(|b, e| {
        let id = e.state().next_id();
        ExprKind::block_expr(e.state().arena, e.span(), b, id)
    });

    literal_parser()
        .or(path_expr_parser())
        .or(if_expr)
        .or(group)
        .or(block)
        .boxed()
}

// ── Postfix (field / method call) ────────────────────────────

fn postfix_parser_inner<'tok, 'src, 'bump, I, P, Ctx>(
    atom: impl Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    use either::Either;

    // Nested Either encoding for postfix ops:
    //   Left(Spur) = field access (.name)
    //   Right(Left((Spur, Vec<Expr>))) = method call (.name(args))
    //   Right(Right(Vec<Expr>)) = function call (args)
    type Op<'a, Ctx> = Either<Spur, Either<(Spur, &'a [Expr<'a, SimpleSpan<usize, Ctx>>]), &'a [Expr<'a, SimpleSpan<usize, Ctx>>]>>;

    let ident = ident_parser();

    let field = just(Token::Dot)
        .ignore_then(ident.clone())
        .and_is(just(Token::LeftParen).not())
        .map(|name| Op::Left(name.name));

    let method = just(Token::Dot)
        .ignore_then(ident.clone())
        .then(parenthesized(
            empty()
                .map_with(
                    |(), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                        BumpVec::<Expr<'bump, SimpleSpan<usize, Ctx>>>::new_in(e.state().arena)
                    },
                )
                .foldl_with(
                    expr_parser.clone().separated_by(just(Token::Comma)),
                    |mut v, arg, _| {
                        v.push(arg);
                        v
                    },
                )
                .map(bumpalo::collections::Vec::into_bump_slice),
        ))
        .map(|(name, args)| Op::Right(Either::Left((name.name, args))));

    let call = parenthesized(
        empty()
            .map_with(
                |(), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    BumpVec::<Expr<'bump, SimpleSpan<usize, Ctx>>>::new_in(e.state().arena)
                },
            )
            .foldl_with(
                expr_parser.clone().separated_by(just(Token::Comma)),
                |mut v, arg, _| {
                    v.push(arg);
                    v
                },
            )
            .map(bumpalo::collections::Vec::into_bump_slice),
    )
    .map(|args| Op::Right(Either::Right(args)));

    atom.foldl_with(
        choice((method, field, call)).repeated(),
        |receiver, op, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
            let arena = e.state().arena;
            let id = e.state().next_id();
            match op {
                Op::Left(name) => ExprKind::field(arena, e.span(), receiver, name, id),
                Op::Right(Either::Left((name, args))) => {
                    ExprKind::method_call(arena, e.span(), receiver, name, args, id)
                }
                Op::Right(Either::Right(args)) => {
                    ExprKind::call(arena, e.span(), receiver, args, id)
                }
            }
        },
    )
    .boxed()
}

// ── Unary ────────────────────────────────────────────────────

fn unary_parser_inner<'tok, 'src, 'bump, I, Ctx>(
    postfix: impl Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
) -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    // `Minus` and `Not` must fold as one interleaved chain, not two nested
    // `repeated()` layers (the old shape had `Minus` fold directly onto
    // `postfix`, so it could never see `Not` as an operand — `not -x`
    // parsed but `-not x` didn't). Collecting both token kinds into one
    // `repeated()` and dispatching the operator per-token in the fold
    // makes prefix nesting symmetric in either order.
    choice((just(Token::Minus), just(Token::Not)))
        .repeated()
        .foldr_with(
            postfix,
            |tok, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let id = e.state().next_id();
                let op = match tok {
                    Token::Minus => UnaryOp::Neg,
                    Token::Not => UnaryOp::Not,
                    _ => unreachable!("choice only yields Minus or Not"),
                };
                ExprKind::unary(e.state().arena, e.span(), op, rhs, id)
            },
        )
        .boxed()
}

// ── Pratt (operator precedence) ──────────────────────────────

pub(super) fn pratt_parser<'tok, 'src, 'bump, I, Ctx>() -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    recursive(|expr| {
        let atom = atom_parser_inner(expr.clone());
        let postfix = postfix_parser_inner(atom, expr.clone());
        let unary = unary_parser_inner(postfix);

        unary.pratt((
            infix(
                left(3),
                just(Token::Plus),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Add, rhs, id)
                },
            ),
            infix(
                left(3),
                just(Token::Minus),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Sub, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Eq),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Eq, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Ne),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Ne, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Lt),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Lt, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Gt),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Gt, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Le),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Le, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Ge),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Ge, rhs, id)
                },
            ),
            infix(
                left(1),
                just(Token::And),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::And, rhs, id)
                },
            ),
            infix(
                left(0),
                just(Token::Or),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Or, rhs, id)
                },
            ),
        ))
    })
    .boxed()
}

#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use chumsky::Parser;

    use crate::parser::ParseState;
    use crate::parser::ast::{Expr, ExprKind, UnaryOp};
    use crate::parser::lexer::lex;

    use super::pratt_parser;

    fn with_parsed_expr(source: &str, f: impl FnOnce(&Expr<'_, chumsky::span::SimpleSpan>)) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);

        let result = pratt_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();

        let expr = result.unwrap_or_else(|e| panic!("parse failed for {source:?}: {e:?}"));
        f(&expr);
    }

    /// Walks a chain of nested `ExprKind::Unary` nodes outer-to-inner,
    /// collecting each `UnaryOp` in the order encountered.
    fn unary_chain(expr: &Expr<'_, chumsky::span::SimpleSpan>) -> Vec<UnaryOp> {
        let mut ops = Vec::new();
        let mut cur = expr;
        while let ExprKind::Unary { op, expr: inner } = cur.kind {
            ops.push(*op);
            cur = inner;
        }
        ops
    }

    #[test]
    fn not_neg_nests_not_outer() {
        // `not -x` -> Not(Neg(x))
        with_parsed_expr("not -x", |e| {
            assert_eq!(unary_chain(e), vec![UnaryOp::Not, UnaryOp::Neg]);
        });
    }

    #[test]
    fn neg_not_nests_neg_outer() {
        // `-not x` -> Neg(Not(x)) — the previously-broken direction.
        with_parsed_expr("-not x", |e| {
            assert_eq!(unary_chain(e), vec![UnaryOp::Neg, UnaryOp::Not]);
        });
    }

    #[test]
    fn double_not() {
        with_parsed_expr("not not x", |e| {
            assert_eq!(unary_chain(e), vec![UnaryOp::Not, UnaryOp::Not]);
        });
    }

    #[test]
    fn double_neg() {
        with_parsed_expr("- - x", |e| {
            assert_eq!(unary_chain(e), vec![UnaryOp::Neg, UnaryOp::Neg]);
        });
    }

    #[test]
    fn triple_mixed_neg_not_neg() {
        // `- not - x` -> Neg(Not(Neg(x)))
        with_parsed_expr("- not - x", |e| {
            assert_eq!(unary_chain(e), vec![UnaryOp::Neg, UnaryOp::Not, UnaryOp::Neg]);
        });
    }
}

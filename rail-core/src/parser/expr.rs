//! expression parsing — literals, identifiers, paths, postfix ops,
//! unary ops, and the pratt (operator-precedence) parser.
//!
//! the expression grammar is the most complex sub-parser in rail. it uses
//! chumsky's pratt combinator to handle operator precedence, and standard
//! recursive combinators for atoms and postfix chains.
//!
//! ```text
//! expr      := atom (postfix_op)*
//! postfix_op := .ident          (field access)
//!            | .ident(args)     (method call)
//!            | (args)           (function call)
//! unary     := -expr | !expr
//! atom      := literal | path | (expr) | { stmts }
//! ```
//!
//! operators (lowest to highest precedence):
//!   `or` (0) < `and` (1) < comparison (2) < `+`, `-` (3)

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
    ast::{BinaryOp, Expr, ExprKind, Ident, Literal, PathIdent, UnaryOp},
    interner::intern,
    lexer::Token,
};

use super::stmt::block_parser;
use super::{BoxedParser, Extra, MapExtra};
use bumpalo::collections::Vec as BumpVec; // +alias

// ── Literal ──────────────────────────────────────────────────

/// parses literal expressions: integers and booleans.
///
/// matches `42`, `true`, `false`. integers are cast from the lexer's
/// `u64` representation to `i64` (the ast type).
pub(super) fn literal_parser<'tok, 'src, 'bump, I>()
-> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    #[allow(clippy::cast_possible_wrap)]
    let int = select! { Token::Int(n) => n as i64 }.map_with(
        |n, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Int(n), id)
        },
    );

    let true_ =
        just(Token::True).map_with(|_, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Bool(true), id)
        });

    let false_ =
        just(Token::False).map_with(|_, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
            let id = e.state().next_id();
            ExprKind::literal(e.state().arena, e.span(), Literal::Bool(false), id)
        });

    int.or(true_).or(false_).boxed()
}

// ── Identifier ───────────────────────────────────────────────

/// parses a single identifier token into an [`Ident`].
///
/// the identifier name is interned via [`intern`] for fast string
/// comparison throughout the compiler pipeline.
pub(super) fn ident_parser<'tok, 'src, 'bump, I>() -> BoxedParser<'tok, 'src, 'bump, I, Ident>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    let ident = select! { Token::Ident(name) => name };
    let on_kw = select! { Token::On => "on" };
    ident.or(on_kw)
        .map_with(
            |name, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| Ident {
                name: intern(name),
                span: e.span(),
                id: e.state().next_id(),
            },
        )
        .boxed()
}

// ── Path ─────────────────────────────────────────────────────

/// parses a path expression: `foo` or `foo::bar::baz`.
///
/// paths are sequences of identifiers separated by `::`. a single
/// identifier is also a valid path (length 1). the parser accumulates
/// segments with `foldl_with`, growing a bump-allocated vector.
pub(super) fn path_expr_parser<'tok, 'src, 'bump, I>()
-> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    ident_parser()
        .map_with(
            |first, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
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
            |segs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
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

/// parses atomic expressions: literals, paths, grouped `(expr)`, and blocks `{ stmts }`.
///
/// this is the bottom of the expression hierarchy. atoms have no
/// associativity and serve as the operand for postfix, unary, and
/// binary operators layered on top by the pratt parser.
///
/// the `expr_parser` parameter enables recursive descent — block
/// expressions and parenthesized groups can themselves contain
/// arbitrary expressions.
fn atom_parser_inner<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    let group = just(Token::LeftParen)
        .ignore_then(expr_parser.clone())
        .then_ignore(just(Token::RightParen))
        .map_with(
            |inner, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let id = e.state().next_id();
                ExprKind::paren(e.state().arena, e.span(), inner, id)
            },
        );

    let block = block_parser(expr_parser).map_with(|b, e| {
        let id = e.state().next_id();
        ExprKind::block_expr(e.state().arena, e.span(), b, id)
    });

    literal_parser()
        .or(path_expr_parser())
        .or(group)
        .or(block)
        .boxed()
}

// ── Postfix (field / method call) ────────────────────────────

/// wraps an atom parser with postfix operations applied via `foldl_with`:
///
/// * `.ident` — field access (no following `(`).
/// * `.ident(args)` — method call with argument list.
/// * `(args)` — free-function call on the atom as receiver.
///
/// postfix ops are left-associative and greedy: `.foo.bar` parses as
/// `(.foo).bar`, and `.foo()` parses as a method call, not a field access
/// followed by a call (the `and_is(just(Token::LeftParen).not())` guard
/// on field prevents that ambiguity).
///
/// encoded as a nested [`Either`](either::Either) to avoid heap-allocating
/// an enum for each postfix op token.
fn postfix_parser_inner<'tok, 'src, 'bump, I, P>(
    atom: impl Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    use either::Either;

    // Nested Either encoding for postfix ops (avoids defining a separate
    // enum just for the intermediate parse step):
    //   Left(Spur) = field access (.name)
    //   Right(Left((Spur, &[Expr]))) = method call (.name(args))
    //   Right(Right(&[Expr])) = function call (args)
    type Op<'a> = Either<Spur, Either<(Spur, &'a [Expr<'a>]), &'a [Expr<'a>]>>;

    let ident = ident_parser();

    // `.ident` — field access. the `and_is(not(LeftParen))` guard ensures
    // that `.foo(...)` is parsed as a method call, not a field followed by a call.
    let field = just(Token::Dot)
        .ignore_then(ident.clone())
        .and_is(just(Token::LeftParen).not())
        .map(|name| Op::Left(name.name));

    // `.ident(args)` — method call. the argument list is built as a
    // BumpVec (arena-allocated) then converted to a slice for the ast.
    let method = just(Token::Dot)
        .ignore_then(ident.clone())
        .then(
            // start with an empty BumpVec, then fold each arg into it.
            empty()
                .map_with(
                    |(), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                        BumpVec::<Expr<'bump>>::new_in(e.state().arena)
                    },
                )
                .foldl_with(
                    expr_parser.clone().separated_by(just(Token::Comma)),
                    |mut v, arg, _| {
                        v.push(arg);
                        v
                    },
                )
                .map(bumpalo::collections::Vec::into_bump_slice)
                .delimited_by(just(Token::LeftParen), just(Token::RightParen)),
        )
        .map(|(name, args)| Op::Right(Either::Left((name.name, args))));

    // `(args)` — free-function call on the atom as receiver.
    // same BumpVec pattern as method calls, but without the leading `.ident`.
    let call = empty()
        .map_with(
            |(), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                BumpVec::<Expr<'bump>>::new_in(e.state().arena)
            },
        )
        .foldl_with(
            expr_parser.clone().separated_by(just(Token::Comma)),
            |mut v, arg, _| {
                v.push(arg);
                v
            },
        )
        .map(bumpalo::collections::Vec::into_bump_slice)
        .delimited_by(just(Token::LeftParen), just(Token::RightParen))
        .map(|args| Op::Right(Either::Right(args)));

    // fold postfix ops left-to-right onto the atom. each op creates a
    // new expression node wrapping the previous one as the receiver.
    atom.foldl_with(
        choice((method, field, call)).repeated(),
        |receiver, op, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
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

/// wraps a postfix parser with unary prefix operators: `-` (negate) and `!` (not).
///
/// operators are applied right-associatively via `foldr_with` so that
/// `--x` parses as `-(-x)`. negation is applied before logical not,
/// matching the typical precedence where `-!x` == `-(!x)`.
fn unary_parser_inner<'tok, 'src, 'bump, I>(
    postfix: impl Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
) -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    let neg = just(Token::Minus).repeated().foldr_with(
        postfix.clone(),
        |_, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
            let id = e.state().next_id();
            ExprKind::unary(e.state().arena, e.span(), UnaryOp::Neg, rhs, id)
        },
    );

    just(Token::Not)
        .repeated()
        .foldr_with(
            neg,
            |_, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let id = e.state().next_id();
                ExprKind::unary(e.state().arena, e.span(), UnaryOp::Not, rhs, id)
            },
        )
        .boxed()
}

// ── Pratt (operator precedence) ──────────────────────────────

/// the top-level expression parser using chumsky's pratt combinator.
///
/// constructs the full expression hierarchy bottom-up:
/// `atom → postfix → unary → binary (pratt)`.
///
/// operator precedence (lowest to highest):
/// | Precedence | Operators    | Associativity |
/// |------------|-------------|---------------|
/// | 0          | `or`        | left          |
/// | 1          | `and`       | left          |
/// | 2          | `==`, `!=`, `<`, `>`, `<=`, `>=` | left |
/// | 3          | `+`, `-`    | left          |
///
/// uses [`recursive`] so that sub-expressions within atoms (grouped
/// `(expr)`, block `{ expr }`) can refer back to this parser.
pub(super) fn pratt_parser<'tok, 'src, 'bump, I>() -> BoxedParser<'tok, 'src, 'bump, I, Expr<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    recursive(|expr| {
        let atom = atom_parser_inner(expr.clone());
        let postfix = postfix_parser_inner(atom, expr.clone());
        let unary = unary_parser_inner(postfix);

        unary.pratt((
            infix(
                left(3),
                just(Token::Plus),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Add, rhs, id)
                },
            ),
            infix(
                left(3),
                just(Token::Minus),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Sub, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Eq),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Eq, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Ne),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Ne, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Lt),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Lt, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Gt),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Gt, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Le),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Le, rhs, id)
                },
            ),
            infix(
                left(2),
                just(Token::Ge),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Ge, rhs, id)
                },
            ),
            infix(
                left(1),
                just(Token::And),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::And, rhs, id)
                },
            ),
            infix(
                left(0),
                just(Token::Or),
                |lhs, _, rhs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                    let id = e.state().next_id();
                    ExprKind::binary(e.state().arena, e.span(), lhs, BinaryOp::Or, rhs, id)
                },
            ),
        ))
    })
    .boxed()
}

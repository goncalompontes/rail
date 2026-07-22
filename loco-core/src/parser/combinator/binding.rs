//! Parser for binding declarations.

use chumsky::{
    Parser,
    input::ValueInput,
    primitive::{choice, just},
    span::SimpleSpan,
};
use chumsky::recursive::recursive;

use crate::{
    parser::ast::{BindingDecl, BindingKind, Expr, FieldInit, FieldValue, InitExpr, InitKind},
    parser::lexer::Token,
};

use super::expr::ident_parser;
use super::types::type_parser;
use super::util::{braced, comma_list};
use super::{BoxedParser, Extra, MapExtra};

// ── Field Init (for `new Type { field: value }`) ─────────

fn field_init_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, FieldInit<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    // A bare identifier is only a `Ref` if nothing that would continue it
    // into a longer expression follows — otherwise fall through to
    // `expr_value` (the full Pratt parser, which already subsumes
    // everything `ref_value` can match: `x`, `other.addr`, `modx::CONST`,
    // `get_addr()`, `x + 1`, ...). Without this lookahead, `choice` commits
    // to `ref_value` on any identifier-led value and truncates the rest.
    //
    // This token list must stay in sync with `pratt_parser`'s binary
    // operators and `postfix_parser_inner`'s field/method/call tokens
    // (both in `expr.rs`) — anything that can immediately follow an
    // identifier to extend it into a longer expression needs to be listed
    // here too.
    //
    // Uses `.then_ignore(lookahead.not())`, not `.and_is(...)` — chumsky's
    // `and_is` reruns its second parser from the *start* of the first
    // parser, not from where it ends, so it can't express "and the next
    // token isn't X" (only "the same tokens don't also match X from here",
    // which is a different, usually-vacuous check).
    let ref_value = ident_parser()
        .then_ignore(
            choice((
                just(Token::LeftParen).ignored(),
                just(Token::Dot).ignored(),
                just(Token::PathSep).ignored(),
                just(Token::Plus).ignored(),
                just(Token::Minus).ignored(),
                just(Token::Eq).ignored(),
                just(Token::Ne).ignored(),
                just(Token::Lt).ignored(),
                just(Token::Gt).ignored(),
                just(Token::Le).ignored(),
                just(Token::Ge).ignored(),
                just(Token::And).ignored(),
                just(Token::Or).ignored(),
            ))
            .not(),
        )
        .map(FieldValue::Ref);

    let expr_value = expr_parser.clone().map(FieldValue::Expr);

    recursive(|field_init_rec| {
        let init_value = just(Token::New)
            .ignore_then(type_parser())
            .then(braced(comma_list(field_init_rec.clone())))
            .map_with(
                |(ty, fields), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    let arena = e.state().arena;
                    let fields = arena.alloc_slice_clone(&fields);
                    FieldValue::Inline(InitExpr::new(ty, InitKind::Named(fields), e.span()))
                },
            );

        ident_parser()
            .then_ignore(just(Token::Colon))
            .then(choice((ref_value, init_value, expr_value)))
            .map_with(
                |(name, value), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                    FieldInit::new(name, value, e.span())
                },
            )
            .boxed()
    })
    .boxed()
}

// ── Binding Decl ─────────────────────────────────────────

pub(super) fn binding_decl_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump BindingDecl<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    let const_value = just(Token::Const)
        .ignore_then(expr_parser.clone())
        .map(BindingKind::Const);

    let init_value = just(Token::New)
        .ignore_then(type_parser())
        .then(braced(comma_list(field_init_parser(expr_parser.clone()))))
        .map_with(
            |(ty, fields), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let arena = e.state().arena;
                let fields = arena.alloc_slice_clone(&fields);
                BindingKind::Init(InitExpr::new(ty, InitKind::Named(fields), e.span()))
            },
        );

    just(Token::Let)
        .ignore_then(ident_parser())
        .then_ignore(just(Token::Equals))
        .then(choice((const_value, init_value)))
        .map_with(
            |(name, value), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let id = e.state().next_id();
                BindingDecl::new(e.state().arena, name, value, e.span(), id)
            },
        )
        .boxed()
}

#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use chumsky::Parser;

    use crate::parser::ast::{BinaryOp, ExprKind, FieldInit};
    use crate::parser::combinator::expr::pratt_parser;
    use crate::parser::lexer::lex;
    use crate::parser::ParseState;

    use super::*;

    fn parse_field_ok(source: &str, f: impl FnOnce(&FieldInit<'_, chumsky::span::SimpleSpan>, &Bump)) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();

        let parser = field_init_parser(pratt_parser());
        let mut state = ParseState::new(&arena);

        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();

        let field = result.unwrap_or_else(|e| panic!("parse failed for {source:?}: {e:?}"));
        f(&field, &arena);
    }

    #[test]
    fn field_value_call() {
        parse_field_ok("addr: get_addr()", |field, _| {
            assert!(matches!(&field.value, FieldValue::Expr(e) if matches!(e.kind, ExprKind::Call { .. })));
        });
    }

    #[test]
    fn field_value_field_access() {
        parse_field_ok("addr: other.addr", |field, _| {
            assert!(matches!(&field.value, FieldValue::Expr(e) if matches!(e.kind, ExprKind::Field { .. })));
        });
    }

    #[test]
    fn field_value_qualified_path() {
        parse_field_ok("addr: modx::CONST", |field, _| {
            match &field.value {
                FieldValue::Expr(e) => match &e.kind {
                    ExprKind::Path(path) => assert_eq!(path.segments.len(), 2),
                    other => panic!("expected Path, got {other:?}"),
                },
                other => panic!("expected Expr, got {other:?}"),
            }
        });
    }

    #[test]
    fn field_value_binary_add() {
        parse_field_ok("addr: x + 1", |field, _| {
            assert!(matches!(
                &field.value,
                FieldValue::Expr(e) if matches!(e.kind, ExprKind::Binary { op: BinaryOp::Add, .. })
            ));
        });
    }

    #[test]
    fn field_value_binary_eq() {
        parse_field_ok("addr: x == y", |field, _| {
            assert!(matches!(
                &field.value,
                FieldValue::Expr(e) if matches!(e.kind, ExprKind::Binary { op: BinaryOp::Eq, .. })
            ));
        });
    }

    #[test]
    fn field_value_method_call() {
        parse_field_ok("addr: x.method()", |field, _| {
            assert!(matches!(&field.value, FieldValue::Expr(e) if matches!(e.kind, ExprKind::MethodCall { .. })));
        });
    }

    /// Regression: a bare identifier must still parse as `Ref`, not `Expr`
    /// — this is the case the lookahead fix must not break.
    #[test]
    fn field_value_bare_ident_is_still_ref() {
        parse_field_ok("addr: x", |field, _| {
            assert!(matches!(&field.value, FieldValue::Ref(_)), "expected Ref, got {:?}", field.value);
        });
    }

    /// Regression: a bare literal must still reach `expr_value` unchanged.
    #[test]
    fn field_value_bare_literal_still_works() {
        parse_field_ok("addr: 42", |field, _| {
            assert!(matches!(&field.value, FieldValue::Expr(e) if matches!(e.kind, ExprKind::Lit(_))));
        });
    }
}

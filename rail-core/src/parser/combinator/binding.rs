//! Parser for binding declarations.

use chumsky::{
    Parser,
    input::ValueInput,
    primitive::{choice, just},
    span::SimpleSpan,
};

use crate::{
    parser::ast::{BindingDecl, BindingKind, Expr, FieldInit, FieldValue, InitExpr, InitKind},
    parser::lexer::Token,
};

use super::expr::ident_parser;
use super::types::type_parser;
use super::util::{braced, comma_list, parenthesized};
use super::{BoxedParser, Extra, MapExtra};

// ── Field Init (for `new Type { field: value }`) ─────────

fn field_init_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, FieldInit<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    let ref_value = ident_parser().map(FieldValue::Ref);

    let init_value = just(Token::New)
        .ignore_then(type_parser())
        .then(parenthesized(comma_list(expr_parser)))
        .map_with(
            |(ty, args), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let args = arena.alloc_slice_clone(&args);
                FieldValue::Inline(InitExpr::new(ty, InitKind::Positional(args), e.span()))
            },
        );

    ident_parser()
        .then_ignore(just(Token::Colon))
        .then(choice((ref_value, init_value)))
        .map_with(
            |(name, value), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                FieldInit::new(name, value, e.span())
            },
        )
        .boxed()
}

// ── Binding Decl ─────────────────────────────────────────

pub(super) fn binding_decl_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump BindingDecl<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    use either::Either;

    let const_value = just(Token::Const)
        .ignore_then(expr_parser.clone())
        .map(BindingKind::Const);

    let init_value = just(Token::New)
        .ignore_then(type_parser())
        .then(
            parenthesized(comma_list(expr_parser.clone()))
                .map(Either::Left)
                .or(braced(comma_list(field_init_parser(expr_parser.clone()))).map(Either::Right)),
        )
        .map_with(
            |(ty, args), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let kind = match args {
                    Either::Left(args) => {
                        let args = arena.alloc_slice_clone(&args);
                        InitKind::Positional(args)
                    }
                    Either::Right(fields) => {
                        let fields = arena.alloc_slice_clone(&fields);
                        InitKind::Named(fields)
                    }
                };
                BindingKind::Init(InitExpr::new(ty, kind, e.span()))
            },
        );

    just(Token::Let)
        .ignore_then(ident_parser())
        .then_ignore(just(Token::Equals))
        .then(choice((const_value, init_value)))
        .map_with(
            |(name, value), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let id = e.state().next_id();
                BindingDecl::new(e.state().arena, name, value, e.span(), id)
            },
        )
        .boxed()
}

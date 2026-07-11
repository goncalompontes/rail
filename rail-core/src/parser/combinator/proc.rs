//! Parser for procedure definitions.

use chumsky::{Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{
    parser::ast::{Expr, Param, ProcDef, Visibility},
    parser::lexer::Token,
};

use super::expr::ident_parser;
use super::stmt::block_parser;
use super::types::type_parser;
use super::util::{comma_list, parenthesized};
use super::{BoxedParser, Extra, MapExtra};

// ── Param List ───────────────────────────────────────────

pub(super) fn param_list_parser<'tok, 'src, 'bump, I>()
-> BoxedParser<'tok, 'src, 'bump, I, Vec<Param<'bump>>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    let param = ident_parser()
        .then_ignore(just(Token::Colon))
        .then(type_parser())
        .map_with(
            |(name, ty), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                Param::new(name, ty, e.span())
            },
        );

    comma_list(param)
}

// ── Proc Def ─────────────────────────────────────────────

pub(super) fn proc_def_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump ProcDef<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    let opt_pub = just(Token::Pub).or_not().map(|p| {
        if p.is_some() {
            Visibility::Public
        } else {
            Visibility::Private
        }
    });

    let params = parenthesized(param_list_parser());

    let ret = just(Token::Minus)
        .ignore_then(just(Token::Gt))
        .ignore_then(type_parser())
        .or_not();

    // Optional `#[intrinsic(Ident)]` attribute preceding a proc definition.
    let opt_intrinsic = just(Token::Pound)
        .ignore_then(just(Token::LeftBracket))
        .ignore_then(just(Token::Intrinsic))
        .ignore_then(just(Token::LeftParen))
        .ignore_then(ident_parser().map(|ident| ident.name))
        .then_ignore(just(Token::RightParen))
        .then_ignore(just(Token::RightBracket))
        .or_not();

    opt_intrinsic
        .then(opt_pub)
        .then_ignore(just(Token::Proc))
        .then(ident_parser())
        .then(params)
        .then(ret)
        .then(block_parser(expr_parser))
        .map_with(
            |(((((opt_intrinsic, public), name), params), ret_ty), body),
             e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let params = arena.alloc_slice_clone(&params);
                let id = e.state().next_id();
                ProcDef::new(arena, public, name, params, ret_ty, opt_intrinsic, body, e.span(), id)
            },
        )
        .boxed()
}

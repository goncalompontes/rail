//! Parser for composite definitions.

use chumsky::{
    IterParser, Parser,
    input::ValueInput,
    primitive::{choice, just},
    span::SimpleSpan,
};

use crate::{
    parser::ast::{CompositeDef, CompositeField, CompositeItem, Expr},
    parser::lexer::Token,
};

use super::actor::actor_def_parser;
use super::expr::ident_parser;
use super::proc::proc_def_parser;
use super::types::type_parser;
use super::util::braced;
use super::{BoxedParser, Extra, MapExtra};

// ── Composite Field ──────────────────────────────────────

fn composite_field_parser<'tok, 'src, 'bump, I, Ctx>()
-> BoxedParser<'tok, 'src, 'bump, I, CompositeField<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    ident_parser()
        .then_ignore(just(Token::Colon))
        .then(type_parser())
        .map_with(
            |(name, ty), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                CompositeField::new(name, ty, e.span())
            },
        )
        .boxed()
}

// ── Composite Def ────────────────────────────────────────

pub(super) fn composite_def_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump CompositeDef<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    use either::Either;

    let field = composite_field_parser().map(Either::Left);

    let member = choice((
        proc_def_parser(expr_parser.clone()).map(|p| Either::Right(CompositeItem::Proc(p))),
        actor_def_parser(expr_parser).map(|a| Either::Right(CompositeItem::Actor(a))),
    ));

    just(Token::Composite)
        .ignore_then(ident_parser())
        .then(braced(
            choice((field, member)).repeated().collect::<Vec<_>>(),
        ))
        .map_with(
            |(name, items), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let arena = e.state().arena;
                let mut fields = Vec::new();
                let mut members = Vec::new();
                for item in items {
                    match item {
                        Either::Left(f) => fields.push(f),
                        Either::Right(m) => members.push(m),
                    }
                }
                let fields = arena.alloc_slice_clone(&fields);
                let members = arena.alloc_slice_clone(&members);
                let id = e.state().next_id();
                CompositeDef::new(arena, name, fields, members, e.span(), id)
            },
        )
        .boxed()
}

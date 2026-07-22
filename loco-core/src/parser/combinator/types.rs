use chumsky::{IterParser, Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{
    parser::ast::{PathIdent, Type},
    parser::lexer::Token,
};

use super::expr::ident_parser;
use super::{BoxedParser, Extra, MapExtra};

// ── Path Identifier ─────────────────────────────────────

pub(super) fn path_ident_parser<'tok, 'src, 'bump, I, Ctx>()
-> BoxedParser<'tok, 'src, 'bump, I, PathIdent<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    ident_parser()
        .separated_by(just(Token::PathSep))
        .at_least(1)
        .collect::<Vec<_>>()
        .map_with(
            |segs, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let span = e.span();
                let segs = e.state().arena.alloc_slice_clone(&segs);
                let id = e.state().next_id();
                PathIdent::new(segs, span, id)
            },
        )
        .boxed()
}

// ── Type ──────────────────────────────────────────────────

pub(super) fn type_parser<'tok, 'src, 'bump, I, Ctx>() -> BoxedParser<'tok, 'src, 'bump, I, Type<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    path_ident_parser()
        .map_with(
            |path, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let id = e.state().next_id();
                Type::new(path, id)
            },
        )
        .boxed()
}

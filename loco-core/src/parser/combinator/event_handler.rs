//! Parser for event handlers: `on <condition> { body }`.
//!
//! `condition` is parsed as an arbitrary expression — the grammar has no
//! way to restrict it to a device-condition method call syntactically,
//! since Rail's expression grammar doesn't distinguish call shapes at
//! parse time. The restriction ("must type-check to `Ty::Condition`") is
//! enforced at typecheck time instead (`check_event_handler`,
//! `semantic/check/typechecker.rs`), the same way `if`'s condition is.

use chumsky::{Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{
    parser::ast::{EventHandlerDecl, Expr},
    parser::lexer::Token,
};

use super::stmt::block_parser;
use super::{BoxedParser, Extra, MapExtra};

// ── Event handler ────────────────────────────────────────

pub(super) fn event_handler_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump EventHandlerDecl<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    just(Token::On)
        .ignore_then(expr_parser.clone())
        .then(block_parser(expr_parser))
        .map_with(
            |(condition, body), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let id = e.state().next_id();
                EventHandlerDecl::new(e.state().arena, condition, body, e.span(), id)
            },
        )
        .boxed()
}

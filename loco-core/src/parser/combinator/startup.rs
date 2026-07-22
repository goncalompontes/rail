//! Parser for startup blocks.

use chumsky::{Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{
    parser::ast::{Block, Expr},
    parser::lexer::Token,
};

use super::stmt::block_parser;
use super::{BoxedParser, Extra};

// ── Startup ──────────────────────────────────────────────

pub(super) fn startup_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump Block<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    just(Token::Startup)
        .ignore_then(block_parser(expr_parser))
        .boxed()
}

//! Parser for startup blocks.

use chumsky::{Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{
    parser::ast::{Block, Expr},
    parser::lexer::Token,
};

use super::stmt::block_parser;
use super::{BoxedParser, Extra};

// ── Startup ──────────────────────────────────────────────

pub(super) fn startup_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump Block<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    just(Token::Startup)
        .ignore_then(block_parser(expr_parser))
        .boxed()
}

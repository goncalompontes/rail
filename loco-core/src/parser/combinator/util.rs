//! Shared combinator helpers for the parser module.
//!
//! These extract common patterns (braced blocks, parenthesized groups,
//! comma-separated lists) so individual parser files stay focused on
//! grammar-specific logic.

use chumsky::{IterParser, Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::parser::lexer::Token;

use super::{BoxedParser, Extra};

/// Wrap a parser inside `{ ... }`.
pub(super) fn braced<'tok, 'src, 'bump, I, O, P, Ctx>(inner: P) -> BoxedParser<'tok, 'src, 'bump, I, O, Ctx>
where
    P: Parser<'tok, I, O, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    inner
        .delimited_by(just(Token::LeftBrace), just(Token::RightBrace))
        .boxed()
}

/// Wrap a parser inside `( ... )`.
pub(super) fn parenthesized<'tok, 'src, 'bump, I, O, P, Ctx>(
    inner: P,
) -> BoxedParser<'tok, 'src, 'bump, I, O, Ctx>
where
    P: Parser<'tok, I, O, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    inner
        .delimited_by(just(Token::LeftParen), just(Token::RightParen))
        .boxed()
}

/// Parse a comma-separated sequence and collect into a `Vec`.
pub(super) fn comma_list<'tok, 'src, 'bump, I, O: 'tok, P, Ctx>(
    parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, Vec<O>, Ctx>
where
    P: Parser<'tok, I, O, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    parser
        .separated_by(just(Token::Comma))
        .collect::<Vec<_>>()
        .boxed()
}

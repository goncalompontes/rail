//! Parser for import declarations.

use chumsky::{Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{parser::ast::ImportDecl, parser::lexer::Token};

use super::expr::ident_parser;
use super::types::path_ident_parser;
use super::util::comma_list;
use super::{BoxedParser, Extra, MapExtra};

// ── Import ────────────────────────────────────────────────

pub(super) fn import_parser<'tok, 'src, 'bump, I, Ctx>()
-> BoxedParser<'tok, 'src, 'bump, I, ImportDecl<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    // `:: { A, B }` — named-selection import (returns Some allocated names)
    let selected = just(Token::PathSep)
        .ignore_then(just(Token::LeftBrace))
        .ignore_then(comma_list(ident_parser().map(|ident| ident.name)))
        .then_ignore(just(Token::RightBrace))
        .map_with(
            |names, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                Some(e.state().arena.alloc_slice_clone(&names))
            },
        );

    // `:: *` — wildcard import (returns None, same type as selected for or())
    let wildcard = just(Token::PathSep)
        .ignore_then(just(Token::Star))
        .map(|_| None::<&'bump mut [lasso::Spur]>);

    just(Token::Import)
        .ignore_then(path_ident_parser())
        .then(selected.or(wildcard).or_not())
        .map_with(
            |(path, names), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| match names {
                Some(Some(names)) => ImportDecl::Selected { path, names },
                Some(None) | None => ImportDecl::Wildcard {
                    path,
                    span: e.span(),
                },
            },
        )
        .boxed()
}

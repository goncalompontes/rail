use chumsky::{IterParser, Parser, input::ValueInput, primitive::just, span::SimpleSpan};

use crate::{ast::ImportDecl, lexer::Token};

use super::expr::ident_parser;
use super::types::path_ident_parser;
use super::{BoxedParser, Extra, MapExtra};

// ── Import ────────────────────────────────────────────────

pub(super) fn import_parser<'tok, 'src, 'bump, I>()
-> BoxedParser<'tok, 'src, 'bump, I, ImportDecl<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    let selected = just(Token::PathSep)
        .ignore_then(just(Token::LeftBrace))
        .ignore_then(
            ident_parser()
                .map(|ident| ident.name)
                .separated_by(just(Token::Comma))
                .collect::<Vec<_>>(),
        )
        .then_ignore(just(Token::RightBrace))
        .map_with(
            |names, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                e.state().arena.alloc_slice_clone(&names)
            },
        );

    just(Token::Import)
        .ignore_then(path_ident_parser())
        .then(selected.or_not())
        .map_with(
            |(path, names), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| match names {
                Some(names) => ImportDecl::Selected { path, names },
                None => ImportDecl::Wildcard {
                    path,
                    span: e.span(),
                },
            },
        )
        .boxed()
}

//! Parser for automation definitions.

use chumsky::{Parser, input::ValueInput, primitive::just, select, span::SimpleSpan};

use crate::{
    parser::ast::{AutomationDef, Expr},
    shared::interner,
    parser::lexer::Token,
};

use super::expr::ident_parser;
use super::stmt::block_parser;
use super::{BoxedParser, Extra, MapExtra};

/// Parses: `automation name = "description" { body }`
pub(super) fn automation_def_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump AutomationDef<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    just(Token::Automation)
        .ignore_then(ident_parser())
        .then_ignore(just(Token::Equals))
        .then(select! { Token::String(s) => s })
        .then(block_parser(expr_parser))
        .map_with(
            |((name, desc), body), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let arena = e.state().arena;
                let description = interner::intern(desc);
                let id = e.state().next_id();
                AutomationDef::new(arena, name, description, body, e.span(), id)
            },
        )
        .boxed()
}

#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use chumsky::Parser;

    use crate::parser::lexer::lex;
    use crate::parser::ParseState;

    use super::automation_def_parser;
    use crate::parser::combinator::expr::pratt_parser;

    fn parse_ok(source: &str) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let parser = automation_def_parser(pratt_parser());
        let mut state = ParseState::new(&arena);
        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();
        assert!(result.is_ok(), "parse failed for {source:?}: {result:?}");
    }

    fn parse_err(source: &str) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let parser = automation_def_parser(pratt_parser());
        let mut state = ParseState::new(&arena);
        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();
        assert!(result.is_err(), "expected parse error for: {source}");
    }

    #[test]
    fn automation_empty_body() {
        parse_ok(r#"automation my_auto = "test" { }"#);
    }

    #[test]
    fn automation_with_body() {
        parse_ok(r#"automation a = "test" { 42; true; }"#);
    }

    #[test]
    fn automation_missing_name() {
        parse_err(r#"automation = "test" { }"#);
    }

    #[test]
    fn automation_missing_description() {
        parse_err(r#"automation a = { }"#);
    }

    #[test]
    fn automation_missing_body() {
        parse_err(r#"automation a = "test""#);
    }
}

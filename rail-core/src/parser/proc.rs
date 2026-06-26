//! procedure declaration parsing.
//!
//! ```text
//! <attributes>* [pub] proc <name>(<params>...) [-> <ret_type>] { <body> }
//! ```
//!
//! procedures are named blocks of code that can take parameters and
//! return a value. the `pub` keyword controls visibility across
//! composite boundaries. parameters are typed (`name: Type`) and
//! comma-separated. optional attributes (`#[intrinsic("name")]`) can
//! appear before the `proc` keyword.

use chumsky::{IterParser, Parser, input::ValueInput, primitive::just, span::SimpleSpan};
use lasso::Spur;

use crate::{
    ast::{Attribute, Expr, Ident, Param, ProcDef},
    interner,
    lexer::Token,
};

use super::expr::ident_parser;
use super::stmt::block_parser;
use super::types::type_parser;
use super::{BoxedParser, Extra, MapExtra};

// ── Param List ───────────────────────────────────────────

/// parses a comma-separated parameter list: `<name>: <type>, ...`.
///
/// used inside the parens of a procedure declaration. each parameter
/// has a name and a type annotation.
pub(super) fn param_list_parser<'tok, 'src, 'bump, I>()
-> BoxedParser<'tok, 'src, 'bump, I, Vec<Param<'bump>>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    ident_parser()
        .then_ignore(just(Token::Colon))
        .then(type_parser())
        .map_with(
            |(name, ty), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                Param::new(name, ty, e.span())
            },
        )
        .separated_by(just(Token::Comma))
        .collect::<Vec<_>>()
        .boxed()
}

// ── Attribute Parser ────────────────────────────────────

/// parses zero or more attribute annotations: `#[name("arg1", "arg2")]`.
///
/// attributes are syntactic metadata attached to declarations. currently
/// only supports string literal arguments.
fn attribute_parser<'tok, 'src, 'bump, I>(
) -> BoxedParser<'tok, 'src, 'bump, I, Vec<Attribute>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    'src: 'tok,
    'bump: 'tok,
{
    // `#[`
    let open = just(Token::Hash).ignore_then(just(Token::LeftBracket));

    // `("arg1", "arg2")` — optional parenthesized string args
    let args = chumsky::select! { Token::String(s) => interner::intern(s) }
        .separated_by(just(Token::Comma))
        .collect::<Vec<Spur>>()
        .delimited_by(just(Token::LeftParen), just(Token::RightParen))
        .or_not()
        .map(Option::unwrap_or_default);

    // `name("arg1", "arg2")` — attribute name followed by optional parenthesized args
    let single = open
        .ignore_then(ident_parser())
        .then(args)
        .then_ignore(just(Token::RightBracket))
        .map_with(
            |(name, args): (Ident, Vec<Spur>),
             e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                Attribute {
                    name: name.name,
                    args,
                    span: e.span(),
                }
            },
        );

    single.repeated().collect::<Vec<Attribute>>().boxed()
}

// ── Proc Def ─────────────────────────────────────────────

/// parses a full procedure declaration: `<attributes>* [pub] proc <name>(<params>) [-> <ret>] { <body> }`.
///
/// the parser chains six components: optional attributes, optional `pub` keyword,
/// `proc` keyword, identifier name, parenthesized parameter list, optional return
/// type arrow, and a brace-delimited block body. all components except attributes,
/// `pub`, and return type are required.
///
/// the `expr_parser` parameter is forwarded to [`block_parser`] so that
/// the procedure body can contain arbitrary expressions.
pub(super) fn proc_def_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump ProcDef<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    // optional attributes before the `proc` keyword
    let attrs = attribute_parser();

    // optional `pub` visibility modifier — `or_not` yields `None` when absent.
    let opt_pub = just(Token::Pub).or_not().map(|p| p.is_some());

    let params = param_list_parser().delimited_by(just(Token::LeftParen), just(Token::RightParen));

    // `-> <type>` — optional return type (arrow + type annotation).
    let ret = just(Token::Minus)
        .ignore_then(just(Token::Gt))
        .ignore_then(type_parser())
        .or_not();

    attrs
        .then(opt_pub)
        .then_ignore(just(Token::Proc))
        .then(ident_parser())
        .then(params)
        .then(ret)
        .then(block_parser(expr_parser))
        .map_with(
            |(((((attrs, public), name), params), ret_ty), body),
             e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let params = arena.alloc_slice_clone(&params);
                let id = e.state().next_id();
                ProcDef::new(arena, public, attrs, name, params, ret_ty, body, e.span(), id)
            },
        )
        .boxed()
}

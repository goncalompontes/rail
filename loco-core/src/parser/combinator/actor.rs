//! Parser for actor definitions.

use chumsky::{
    IterParser, Parser,
    input::ValueInput,
    primitive::{choice, just},
    span::SimpleSpan,
};

use crate::{
    parser::ast::{ActorDef, ActorState, ActorTransition, Expr, InitialState},
    parser::lexer::Token,
};

use super::expr::ident_parser;
use super::util::braced;
use super::{BoxedParser, Extra, MapExtra};

// ── Transition ──────────────────────────────────────────────

fn single_unconditional_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, ActorTransition<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    just(Token::FatArrow)
        .ignore_then(ident_parser())
        .then(just(Token::Do).ignore_then(expr_parser).or_not())
        .map_with(
            |(target, action), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                ActorTransition::new(target, None, action, e.span())
            },
        )
        .boxed()
}

fn conditional_transition_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, ActorTransition<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    just(Token::On)
        .ignore_then(expr_parser.clone())
        .then_ignore(just(Token::FatArrow))
        .then(ident_parser())
        .then(just(Token::Do).ignore_then(expr_parser).or_not())
        .map_with(
            |((cond, target), action), e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                ActorTransition::new(target, Some(cond), action, e.span())
            },
        )
        .boxed()
}

// ── State Entry ─────────────────────────────────────────────

fn state_entry_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, ActorState<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    let state_header = choice((
        just(Token::Start)
            .ignore_then(just(Token::State))
            .map(|_| InitialState::Yes),
        just(Token::State).map(|_| InitialState::No),
    ))
    .then(ident_parser());

    let single_uncond = single_unconditional_parser(expr_parser.clone()).map(|t| vec![t]);

    let multi_cond = conditional_transition_parser(expr_parser)
        .repeated()
        .at_least(2)
        .collect::<Vec<_>>();

    state_header
        .then(choice((single_uncond, multi_cond)))
        .map_with(
            |((initial, name), transitions),
             e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let transitions = arena.alloc_slice_clone(&transitions);
                let id = e.state().next_id();
                ActorState::new(initial, name, transitions, e.span(), id)
            },
        )
        .boxed()
}

// ── Actor Def ────────────────────────────────────────────

pub(super) fn actor_def_parser<'tok, 'src, 'bump, I, P>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, &'bump ActorDef<'bump>>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan>,
    P: Parser<'tok, I, Expr<'bump>, Extra<'tok, 'src, 'bump>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
{
    let state_entries = braced(
        state_entry_parser(expr_parser)
            .repeated()
            .collect::<Vec<_>>(),
    );

    just(Token::Actor)
        .ignore_then(state_entries)
        .map_with(
            |states, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump>>| {
                let arena = e.state().arena;
                let states = arena.alloc_slice_clone(&states);
                ActorDef::new(arena, states, e.span())
            },
        )
        .boxed()
}

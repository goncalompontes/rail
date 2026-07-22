//! Parser for top-level program structure.

use chumsky::{IterParser, Parser, input::ValueInput, primitive::choice, span::SimpleSpan};

use crate::{
    parser::ast::{Expr, Program, ProgramItem},
    parser::lexer::Token,
};

use super::automation::automation_def_parser;
use super::binding::binding_decl_parser;
use super::composite::composite_def_parser;
use super::event_handler::event_handler_parser;
use super::import::import_parser;
use super::proc::proc_def_parser;
use super::route::route_def_parser;
use super::startup::startup_parser;
use super::{BoxedParser, Extra, MapExtra};

// ── Top-Level Item ───────────────────────────────────────

pub(super) fn item_parser<'tok, 'src, 'bump, I, P, Ctx>(
    expr_parser: P,
) -> BoxedParser<'tok, 'src, 'bump, I, ProgramItem<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    P: Parser<'tok, I, Expr<'bump, SimpleSpan<usize, Ctx>>, Extra<'tok, 'src, 'bump, Ctx>> + Clone + 'tok,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    choice((
        automation_def_parser(expr_parser.clone()).map(ProgramItem::Automation),
        binding_decl_parser(expr_parser.clone()).map(ProgramItem::Binding),
        composite_def_parser(expr_parser.clone()).map(ProgramItem::Composite),
        event_handler_parser(expr_parser.clone()).map(ProgramItem::EventHandler),
        import_parser().map_with(
            |import, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                ProgramItem::Import(e.state().arena.alloc(import))
            },
        ),
        proc_def_parser(expr_parser.clone()).map(ProgramItem::Proc),
        route_def_parser(expr_parser.clone()).map(ProgramItem::Route),
        startup_parser(expr_parser).map(ProgramItem::Startup),
    ))
    .boxed()
}

// ── Program ──────────────────────────────────────────────

#[must_use]
pub fn program_parser<'tok, 'src, 'bump, I, Ctx>()
-> BoxedParser<'tok, 'src, 'bump, I, &'bump Program<'bump, SimpleSpan<usize, Ctx>>, Ctx>
where
    I: ValueInput<'tok, Token = Token<'src>, Span = SimpleSpan<usize, Ctx>>,
    'src: 'tok,
    'bump: 'tok,
    Ctx: Clone + Copy + 'tok,
{
    use super::expr::pratt_parser;

    let expr_parser = pratt_parser();
    let item = item_parser(expr_parser);

    item.repeated()
        .collect::<Vec<_>>()
        .map_with(
            |items, e: &mut MapExtra<'_, '_, I, Extra<'tok, 'src, 'bump, Ctx>>| {
                let arena = e.state().arena;
                let items = arena.alloc_slice_clone(&items);
                Program::new(arena, items)
            },
        )
        .boxed()
}

// ── Tests ────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use bumpalo::Bump;
    use chumsky::Parser;

    use crate::parser::lexer::lex;
    use crate::parser::ParseState;

    use super::program_parser;

    fn parse_ok(source: &str) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();

        let parser = program_parser();
        let mut state = ParseState::new(&arena);

        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();

        assert!(result.is_ok(), "parse failed for {source:?}: {result:?}");
    }

    fn parse_err(source: &str) {
        let arena = Bump::new();
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();

        let parser = program_parser();
        let mut state = ParseState::new(&arena);

        let result = parser
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result();

        assert!(result.is_err(), "expected parse error for: {source}");
    }

    // ── Import ───────────────────────────────────────────

    #[test]
    fn import_wildcard() {
        parse_ok("import foo::bar");
    }

    #[test]
    fn import_selected() {
        parse_ok("import foo::{A, B}");
    }

    #[test]
    fn import_empty_path() {
        parse_err("import");
    }

    // ── Proc ─────────────────────────────────────────────

    #[test]
    fn proc_empty() {
        parse_ok("proc foo() { }");
    }

    #[test]
    fn proc_with_params() {
        parse_ok("proc foo(x: Int, y: Bool) { }");
    }

    #[test]
    fn proc_with_ret() {
        parse_ok("proc foo() -> Bool { }");
    }

    #[test]
    fn proc_pub() {
        parse_ok("pub proc foo() { }");
    }

    #[test]
    fn proc_with_body() {
        let source = "proc foo() { 42; true; }";
        parse_ok(source);
    }

    #[test]
    fn proc_missing_body() {
        parse_err("proc foo()");
    }

    // ── Composite ────────────────────────────────────────

    #[test]
    fn composite_empty() {
        parse_ok("composite Foo { }");
    }

    #[test]
    fn composite_with_field() {
        parse_ok("composite Foo { signal: Signal }");
    }

    #[test]
    fn composite_with_proc() {
        parse_ok("composite Foo { proc run() { } }");
    }

    #[test]
    fn composite_with_actor() {
        parse_ok("composite Foo { actor { start state Idle => Active } }");
    }

    #[test]
    fn composite_field_and_proc() {
        parse_ok("composite Foo { signal: Signal proc run() { } }");
    }

    #[test]
    fn composite_field_and_actor() {
        parse_ok("composite Foo { signal: Signal actor { start state Idle => Active } }");
    }

    // ── Actor (inside composite) ─────────────────────────

    #[test]
    fn actor_empty() {
        parse_ok("composite Foo { actor { } }");
    }

    #[test]
    fn actor_unconditional_transition() {
        parse_ok("composite Foo { actor { state Idle => Active } }");
    }

    #[test]
    fn actor_conditional_transition() {
        parse_ok("composite Foo { actor { state Idle on a => B do { } on c => D } }");
    }

    #[test]
    fn actor_multiple_conditional() {
        parse_ok("composite Foo { actor { state Idle on a => B on c => D } }");
    }

    #[test]
    fn actor_start_state() {
        parse_ok("composite Foo { actor { start state Idle => Active } }");
    }

    #[test]
    fn actor_multiple_states() {
        parse_ok("composite Foo { actor { start state Idle => Warning state Warning => Idle } }");
    }

    // ── Actor error cases ────────────────────────────────

    #[test]
    fn actor_state_no_transitions() {
        parse_err("composite Foo { actor { state Idle } }");
    }

    #[test]
    fn actor_single_conditional_invalid() {
        parse_err("composite Foo { actor { state Idle on x => Y } }");
    }

    #[test]
    fn actor_mixed_uncond_and_cond() {
        parse_err("composite Foo { actor { state Idle => A on x => B } }");
    }

    // ── Binding ──────────────────────────────────────────

    #[test]
    fn binding_const_int() {
        parse_ok("let x = const 42");
    }

    #[test]
    fn binding_new_named_expr() {
        parse_ok("let s = new Sensor { sig: sensor_pin }");
    }

    #[test]
    fn binding_new_named() {
        parse_ok("let s = new Sensor { signal: sig }");
    }

    #[test]
    fn binding_missing_value() {
        parse_err("let x =");
    }

    // ── Startup ──────────────────────────────────────────

    #[test]
    fn startup_empty() {
        parse_ok("startup { }");
    }

    #[test]
    fn startup_with_body() {
        let source = "startup { 42; true; }";
        parse_ok(source);
    }

    // ── Event handler ────────────────────────────────────

    #[test]
    fn event_handler_empty_body() {
        parse_ok("on sensor.is_active() { }");
    }

    #[test]
    fn event_handler_with_body() {
        parse_ok("on sensor.is_active() { sensor.is_active(); }");
    }

    #[test]
    fn event_handler_produces_program_item_event_handler() {
        use crate::parser::ast::ProgramItem;

        let arena = Bump::new();
        let source = "on sensor.is_active() { }";
        let tokens: Vec<_> = lex(source).map(|(tok, _)| tok).collect();
        let mut state = ParseState::new(&arena);

        let program = program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
            .unwrap_or_else(|e| panic!("parse failed for {source:?}: {e:?}"));

        assert_eq!(program.items.len(), 1);
        assert!(matches!(program.items[0], ProgramItem::EventHandler(_)));
    }

    // ── Route ────────────────────────────────────────────

    #[test]
    fn route_empty_body() {
        parse_ok(r#"route r = "test" { }"#);
    }

    #[test]
    fn route_with_body() {
        parse_ok(r#"route r = "test" { 42; true; }"#);
    }

    #[test]
    fn route_missing_equals() {
        parse_err(r#"route "test" { }"#);
    }

    #[test]
    fn route_missing_body() {
        parse_err(r#"route r = "test""#);
    }

    // ── Automation ───────────────────────────────────────

    #[test]
    fn automation_empty_body() {
        parse_ok(r#"automation a = "test" { }"#);
    }

    #[test]
    fn automation_with_body() {
        parse_ok(r#"automation a = "test" { 42; true; }"#);
    }

    #[test]
    fn automation_missing_body() {
        parse_err(r#"automation a = "test""#);
    }

    // ── Full program ─────────────────────────────────────

    #[test]
    fn empty_program() {
        parse_ok("");
    }

    #[test]
    fn program_import_and_proc() {
        let source = "import foo proc bar() { }";
        parse_ok(source);
    }

    #[test]
    fn program_multiple_items() {
        let source = "\
            import foo\n\
            proc bar() { }\n\
            composite Baz { }\n\
            let x = const 1\n\
            startup { }\n\
        ";
        parse_ok(source);
    }

    // ── Edge cases ───────────────────────────────────────

    #[test]
    fn top_level_actor_invalid() {
        parse_err("actor Foo { state Idle => A }");
    }
}

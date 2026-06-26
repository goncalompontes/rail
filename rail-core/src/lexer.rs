//! lexer / tokenizer for the Rail DSL.
//!
//! built on top of [`logos`] for fast, zero-copy lexing. the lexer produces a
//! stream of spanned [`Token`] values that the parser (in [`crate::parser`]) consumes.
//!
//! whitespace and line comments (`//`) are skipped automatically via logos
//! skip rules. unrecognized input produces [`Token::Error`] instead of failing
//! immediately, allowing the parser to report multiple errors.

use std::fmt;
use std::ops::Range;

use chumsky::{
    input::{Input, Stream, ValueInput},
    span::SimpleSpan,
};
use logos::Logos;

/// Span type compatible with ariadne diagnostics.
///
/// a [`Range<usize>`] representing byte offsets into the source text.
pub type Span = Range<usize>;

/// A single token in the Rail language, annotated by [`logos`].
///
/// each token carries a lifetime parameter `'src` that borrows from the
/// source text for string literals and identifiers — no copies are made
/// for those token kinds.
///
/// unrecognized characters produce [`Token::Error`] rather than halting,
/// enabling error recovery in the parser.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Logos)]
#[logos(skip(r"[ \t\n\r\f]+"))]
#[logos(skip(r"//[^\n]*", allow_greedy = true))]
pub enum Token<'src> {
    // Keywords
    /// `actor` keyword — introduces an anonymous actor (state machine).
    #[token("actor")]
    Actor,
    /// `automation` keyword.
    #[token("automation")]
    Automation,
    /// `composite` keyword — introduces a composite type definition.
    #[token("composite")]
    Composite,
    /// `do` keyword — introduces an action block in state transitions.
    #[token("do")]
    Do,
    /// `else` keyword — else branch of an `if` expression.
    #[token("else")]
    Else,
    /// `false` keyword — boolean false literal.
    #[token("false")]
    False,
    /// `const` keyword — compile-time constant expression.
    #[token("const")]
    Const,
    /// `let` keyword — introduces a binding declaration.
    #[token("let")]
    Let,
    /// `new` keyword — device or composite instantiation.
    #[token("new")]
    New,
    /// `not` keyword — logical negation operator.
    #[token("not")]
    Not,
    /// `proc` keyword — introduces a procedure definition.
    #[token("proc")]
    Proc,
    /// `start` keyword — marks a state as the initial state of an actor.
    #[token("start")]
    Start,
    /// `startup` keyword — introduces the boot-time startup block.
    #[token("startup")]
    Startup,
    /// `for` keyword — loop construct.
    #[token("for")]
    For,
    /// `if` keyword — conditional expression.
    #[token("if")]
    If,
    /// `impl` keyword.
    #[token("impl")]
    Impl,
    /// `import` keyword — module import declaration.
    #[token("import")]
    Import,
    /// `layout` keyword.
    #[token("layout")]
    Layout,
    /// `on` keyword — event condition prefix in state transitions.
    #[token("on")]
    On,
    /// `or` keyword — logical disjunction operator.
    #[token("or")]
    Or,
    /// `and` keyword — logical conjunction operator.
    #[token("and")]
    And,
    /// `pin` keyword — GPIO pin designation.
    #[token("pin")]
    Pin,
    /// `pub` keyword — visibility modifier (makes items public).
    #[token("pub")]
    Pub,
    /// `state` keyword — introduces a named state in an actor state machine.
    #[token("state")]
    State,
    /// `true` keyword — boolean true literal.
    #[token("true")]
    True,

    // Punctuation
    /// `{` — left brace, opens a block or composite body.
    #[token("{")]
    LeftBrace,
    /// `}` — right brace, closes a block or composite body.
    #[token("}")]
    RightBrace,
    /// `(` — left parenthesis, opens a grouped expression or argument list.
    #[token("(")]
    LeftParen,
    /// `)` — right parenthesis, closes a grouped expression or argument list.
    #[token(")")]
    RightParen,
    /// `,` — comma, separates items in lists and function arguments.
    #[token(",")]
    Comma,
    /// `:` — colon, used in type annotations (`name: Type`).
    #[token(":")]
    Colon,
    /// `=` — equals sign, used in bindings (`let x = ...`).
    #[token("=")]
    Equals,
    /// `.` — dot, field access operator.
    #[token(".")]
    Dot,
    /// `=>` — fat arrow, transition syntax in actor states.
    #[token("=>")]
    FatArrow,
    /// `::` — path separator, for qualified names (`foo::bar`).
    #[token("::")]
    PathSep,
    /// `+` — addition operator.
    #[token("+")]
    Plus,
    /// `-` — subtraction / negation operator.
    #[token("-")]
    Minus,
    /// `==` — equality comparison operator.
    #[token("==")]
    Eq,
    /// `!=` — inequality comparison operator.
    #[token("!=")]
    Ne,
    /// `<` — less-than comparison operator.
    #[token("<")]
    Lt,
    /// `>` — greater-than comparison operator.
    #[token(">")]
    Gt,
    /// `<=` — less-than-or-equal comparison operator.
    #[token("<=")]
    Le,
    /// `>=` — greater-than-or-equal comparison operator.
    #[token(">=")]
    Ge,
    /// `#` — hash, starts an attribute annotation `#[...]`.
    #[token("#")]
    Hash,
    /// `[` — left bracket, opens an attribute argument list.
    #[token("[")]
    LeftBracket,
    /// `]` — right bracket, closes an attribute argument list.
    #[token("]")]
    RightBracket,
    /// `;` — semicolon, terminates statements.
    #[token(";")]
    Semicolon,

    // Literals (borrowed from source)
    /// an integer literal (e.g. `42`, `0`, `999`).
    #[regex("[0-9]+", |lex| lex.slice().parse().ok())]
    Int(u64),
    /// a quoted string literal (e.g. `"hello"`).
    ///
    /// the quotes are stripped; the content borrows from the source text.
    #[regex(r#""[^"]*""#, |lex| {
        let s = lex.slice();
        &s[1..s.len() - 1]
    })]
    String(&'src str),

    // Identifiers (borrowed from source)
    /// an identifier: `[a-zA-Z_][a-zA-Z0-9_]*`.
    ///
    /// borrows from the source text — no heap allocation for names.
    #[regex("[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice())]
    Ident(&'src str),

    /// unrecognized input — the lexer does not halt on errors.
    ///
    /// the parser can use this to produce error messages about unexpected
    /// characters without aborting.
    Error,
}

/// Lexes `source` into an iterator of spanned tokens.
///
/// whitespace and `//` line comments are skipped automatically. unrecognized
/// characters produce [`Token::Error`] with their span rather than panicking,
/// enabling the parser to report multiple errors.
pub fn lex(source: &str) -> impl Iterator<Item = (Token<'_>, SimpleSpan)> + '_ {
    Token::lexer(source)
        .spanned()
        .map(|(result, span)| (result.unwrap_or(Token::Error), span.into()))
}

/// Convenience wrapper: collects [`lex`] output into a `Vec`.
#[must_use]
pub fn lex_to_vec(source: &str) -> Vec<(Token<'_>, SimpleSpan)> {
    lex(source).collect()
}

/// Produces a chumsky-compatible [`ValueInput`] stream from `source`.
///
/// wraps the [`lex`] iterator into a [`Stream`] with a computed end offset
/// so the parser can use chumsky's span tracking.
#[must_use]
pub fn token_stream(
    source: &str,
) -> impl ValueInput<'_, Span = SimpleSpan, Token = Token<'_>> + '_ {
    Stream::from_iter(lex(source)).map((0..source.len()).into(), |(t, s): (_, _)| (t, s))
}

impl fmt::Display for Token<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Actor => write!(f, "'actor'"),
            Token::Automation => write!(f, "'automation'"),
            Token::Composite => write!(f, "'composite'"),
            Token::Do => write!(f, "'do'"),
            Token::Else => write!(f, "'else'"),
            Token::False => write!(f, "'false'"),
            Token::Const => write!(f, "'const'"),
            Token::Let => write!(f, "'let'"),
            Token::New => write!(f, "'new'"),
            Token::Not => write!(f, "'not'"),
            Token::Proc => write!(f, "'proc'"),
            Token::Start => write!(f, "'start'"),
            Token::Startup => write!(f, "'startup'"),
            Token::For => write!(f, "'for'"),
            Token::If => write!(f, "'if'"),
            Token::Impl => write!(f, "'impl'"),
            Token::Import => write!(f, "'import'"),
            Token::Layout => write!(f, "'layout'"),
            Token::On => write!(f, "'on'"),
            Token::Or => write!(f, "'or'"),
            Token::And => write!(f, "'and'"),
            Token::Pin => write!(f, "'pin'"),
            Token::Pub => write!(f, "'pub'"),
            Token::State => write!(f, "'state'"),
            Token::True => write!(f, "'true'"),
            Token::LeftBrace => write!(f, "'{{'"),
            Token::RightBrace => write!(f, "'}}'"),
            Token::LeftParen => write!(f, "'('"),
            Token::RightParen => write!(f, "')'"),
            Token::Comma => write!(f, "','"),
            Token::Colon => write!(f, "':'"),
            Token::Equals => write!(f, "'='"),
            Token::Dot => write!(f, "'.'"),
            Token::FatArrow => write!(f, "'=>'"),
            Token::PathSep => write!(f, "'::'"),
            Token::Plus => write!(f, "'+'"),
            Token::Minus => write!(f, "'-'"),
            Token::Eq => write!(f, "'=='"),
            Token::Ne => write!(f, "'!='"),
            Token::Lt => write!(f, "'<'"),
            Token::Gt => write!(f, "'>'"),
            Token::Le => write!(f, "'<='"),
            Token::Ge => write!(f, "'>='"),
            Token::Hash => write!(f, "'#'"),
            Token::LeftBracket => write!(f, "'['"),
            Token::RightBracket => write!(f, "']'"),
            Token::Semicolon => write!(f, "';'"),
            Token::Int(n) => write!(f, "integer '{n}'"),
            Token::String(s) => write!(f, "string \"{s}\""),
            Token::Ident(s) => write!(f, "identifier '{s}'"),
            Token::Error => write!(f, "unexpected character"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: lexes `source` and discards spans, returning only tokens.
    fn collect(source: &str) -> Vec<Token<'_>> {
        lex(source).map(|(tok, _)| tok).collect()
    }

    #[test]
    fn test_keywords() {
        let tokens = collect(
            "actor automation composite const do else false for if impl import layout let new on or and pin proc pub start startup state true",
        );
        assert_eq!(
            tokens,
            vec![
                Token::Actor,
                Token::Automation,
                Token::Composite,
                Token::Const,
                Token::Do,
                Token::Else,
                Token::False,
                Token::For,
                Token::If,
                Token::Impl,
                Token::Import,
                Token::Layout,
                Token::Let,
                Token::New,
                Token::On,
                Token::Or,
                Token::And,
                Token::Pin,
                Token::Proc,
                Token::Pub,
                Token::Start,
                Token::Startup,
                Token::State,
                Token::True,
            ]
        );
    }

    #[test]
    fn test_punctuation() {
        let tokens = collect("{ } ( ) , : = . => :: ; + - == != < > <= >=");
        assert_eq!(
            tokens,
            vec![
                Token::LeftBrace,
                Token::RightBrace,
                Token::LeftParen,
                Token::RightParen,
                Token::Comma,
                Token::Colon,
                Token::Equals,
                Token::Dot,
                Token::FatArrow,
                Token::PathSep,
                Token::Semicolon,
                Token::Plus,
                Token::Minus,
                Token::Eq,
                Token::Ne,
                Token::Lt,
                Token::Gt,
                Token::Le,
                Token::Ge,
            ]
        );
    }

    #[test]
    fn test_literals() {
        let tokens = collect("42 0 999");
        assert_eq!(tokens, vec![Token::Int(42), Token::Int(0), Token::Int(999)]);
    }

    #[test]
    fn test_string_literal() {
        let tokens = collect(r#""hello" "world""#);
        assert_eq!(tokens, vec![Token::String("hello"), Token::String("world")]);
    }

    #[test]
    fn test_identifiers() {
        let tokens = collect("foo bar_baz _private");
        assert_eq!(
            tokens,
            vec![
                Token::Ident("foo"),
                Token::Ident("bar_baz"),
                Token::Ident("_private"),
            ]
        );
    }

    #[test]
    fn test_comments_skipped() {
        let tokens = collect("// this is a comment\n42");
        assert_eq!(tokens, vec![Token::Int(42)]);
    }

    #[test]
    fn test_whitespace_skipped() {
        let tokens = collect("  \t\n\r  ");
        assert!(tokens.is_empty());
    }

    #[test]
    fn test_error_on_bad_input() {
        let tokens: Vec<_> = lex("@").collect();
        assert_eq!(tokens, vec![(Token::Error, (0..1).into())]);
    }

    #[test]
    fn test_spans() {
        let tokens: Vec<_> = lex("42").collect();
        assert_eq!(tokens, vec![(Token::Int(42), (0..2).into())]);
    }

    #[test]
    fn test_empty_source() {
        let tokens = collect("");
        assert!(tokens.is_empty());
    }

    #[test]
    fn test_only_comments() {
        let tokens = collect("// line 1\n// line 2\n// line 3");
        assert!(tokens.is_empty());
    }

    #[test]
    fn test_consecutive_errors() {
        let tokens: Vec<_> = lex("@$%").collect();
        assert_eq!(
            tokens,
            vec![
                (Token::Error, (0..1).into()),
                (Token::Error, (1..2).into()),
                (Token::Error, (2..3).into()),
            ]
        );
    }

    #[test]
    fn test_operators_adjacent_no_space() {
        let tokens = collect("==!=<<=>>=");
        assert_eq!(
            tokens,
            vec![
                Token::Eq,
                Token::Ne,
                Token::Lt,
                Token::Le,
                Token::Gt,
                Token::Ge,
            ]
        );
    }

    #[test]
    fn test_fat_arrow_not_split() {
        let tokens = collect("=>");
        assert_eq!(tokens, vec![Token::FatArrow]);
    }

    #[test]
    fn test_path_sep_not_split() {
        let tokens = collect("::");
        assert_eq!(tokens, vec![Token::PathSep]);
    }

    #[test]
    fn test_lex_to_vec() {
        let result = lex_to_vec("42 foo");
        assert_eq!(result.len(), 2);
        assert_eq!(result[0], (Token::Int(42), (0..2).into()));
        assert_eq!(result[1], (Token::Ident("foo"), (3..6).into()));
    }

    #[test]
    fn test_display_for_tokens() {
        assert_eq!(Token::Actor.to_string(), "'actor'");
        assert_eq!(Token::Int(42).to_string(), "integer '42'");
        assert_eq!(Token::Ident("foo").to_string(), "identifier 'foo'");
        assert_eq!(Token::String("hi").to_string(), r#"string "hi""#);
        assert_eq!(Token::Error.to_string(), "unexpected character");
        assert_eq!(Token::FatArrow.to_string(), "'=>'");
    }

    #[test]
    fn test_ident_borrows_source() {
        let source = "hello_world";
        let tokens: Vec<_> = lex(source).collect();
        assert_eq!(tokens.len(), 1);
        let (tok, span) = &tokens[0];
        assert_eq!(*span, (0..11).into());
        if let Token::Ident(s) = tok {
            assert_eq!(*s, &source[0..11]);
        } else {
            panic!("expected Ident token");
        }
    }
}

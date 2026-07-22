//! Tokenizer — logos-based lexer that produces a token stream from Rail source text.
use std::fmt;

use chumsky::{
    input::{Input, Stream, ValueInput},
    span::{Span as _, SimpleSpan},
};
use lasso::Spur;
use logos::Logos;

use crate::shared::span::Span;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Logos)]
#[logos(skip(r"[ \t\n\r\f]+"))]
#[logos(skip(r"//[^\n]*", allow_greedy = true))]
pub enum Token<'src> {
    // Keywords
    #[token("actor")]
    Actor,
    #[token("automation")]
    Automation,
    #[token("composite")]
    Composite,
    #[token("do")]
    Do,
    #[token("else")]
    Else,
    #[token("false")]
    False,
    #[token("const")]
    Const,
    #[token("let")]
    Let,
    #[token("new")]
    New,
    #[token("not")]
    Not,
    #[token("proc")]
    Proc,
    #[token("start")]
    Start,
    #[token("startup")]
    Startup,
    #[token("for")]
    For,
    #[token("fork")]
    Fork,
    #[token("if")]
    If,
    #[token("impl")]
    Impl,
    #[token("import")]
    Import,
    #[token("layout")]
    Layout,
    #[token("on")]
    On,
    #[token("or")]
    Or,
    #[token("and")]
    And,
    #[token("pub")]
    Pub,
    #[token("route")]
    Route,
    #[token("send")]
    Send,
    #[token("state")]
    State,
    #[token("intrinsic")]
    Intrinsic,
    #[token("launch")]
    Launch,
    #[token("true")]
    True,

    // Punctuation
    #[token("#")]
    Pound,
    #[token("[")]
    LeftBracket,
    #[token("]")]
    RightBracket,
    #[token("{")]
    LeftBrace,
    #[token("}")]
    RightBrace,
    #[token("(")]
    LeftParen,
    #[token(")")]
    RightParen,
    #[token(",")]
    Comma,
    #[token(":")]
    Colon,
    #[token("=")]
    Equals,
    #[token(".")]
    Dot,
    #[token("=>")]
    FatArrow,
    #[token("::")]
    PathSep,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("==")]
    Eq,
    #[token("!=")]
    Ne,
    #[token("<")]
    Lt,
    #[token(">")]
    Gt,
    #[token("<=")]
    Le,
    #[token(">=")]
    Ge,
    #[token(";")]
    Semicolon,
    #[token("*")]
    Star,

    // Literals (borrowed from source)
    #[regex("[0-9]+", |lex| lex.slice().parse().ok())]
    Int(u64),
    #[regex(r#""[^"]*""#, |lex| {
        let s = lex.slice();
        &s[1..s.len() - 1]
    })]
    String(&'src str),

    /// A character literal: `'a'`, `'1'` (single printable ASCII characters only).
    #[regex(r"'[^'\\]'", |lex| {
        let s = lex.slice();
        s.as_bytes()[1] as char
    })]
    Char(char),

    // Identifiers (borrowed from source)
    #[regex("[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice())]
    Ident(&'src str),

    // Unrecognized input — produced by [`logos`] when no pattern matches.
    Error,
}

/// Kinds of errors produced during lexing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexErrorKind {
    /// A character that does not match any token pattern.
    InvalidCharacter,
}

impl fmt::Display for LexErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LexErrorKind::InvalidCharacter => write!(f, "invalid character"),
        }
    }
}

/// A lex error with its source location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub span: SimpleSpan,
    pub kind: LexErrorKind,
}

/// Lex source text into an iterator of spanned tokens.
/// Unrecognized characters are mapped to `Token::Error` instead of failing.
pub fn lex(source: &str) -> impl Iterator<Item = (Token<'_>, SimpleSpan)> + '_ {
    Token::lexer(source)
        .spanned()
        .map(|(result, span)| (result.unwrap_or(Token::Error), span.into()))
}

/// Convenience: collect [`lex`] into a `Vec`.
#[must_use]
pub fn lex_to_vec(source: &str) -> Vec<(Token<'_>, SimpleSpan)> {
    lex(source).collect()
}

/// Lex source text, returning an error if any token is unrecognized.
///
/// Unlike [`lex`] which silently maps unrecognized characters to
/// `Token::Error`, this function returns a `Vec<LexError>` describing
/// each invalid token and its source location.
///
/// # Errors
///
/// Returns `Err(Vec<LexError>)` if the source contains any unrecognized
/// characters. Each `LexError` carries the span and kind of the
/// unrecognized token.
pub fn lex_with_errors(source: &str) -> Result<Vec<(Token<'_>, SimpleSpan)>, Vec<LexError>> {
    let tokens: Vec<(Token<'_>, SimpleSpan)> = lex(source).collect();
    let errors: Vec<LexError> = tokens
        .iter()
        .filter(|(token, _)| matches!(token, Token::Error))
        .map(|(_, span)| LexError {
            span: *span,
            kind: LexErrorKind::InvalidCharacter,
        })
        .collect();
    if errors.is_empty() {
        Ok(tokens)
    } else {
        Err(errors)
    }
}

/// Creates a chumsky-compatible [`ValueInput`] token stream from source text.
///
/// This is the primary input for the parser. Internally it wraps [`lex`] in a
/// chumsky [`Stream`] mapped to the full source range.
///
/// Spans produced here carry `Context = ()` (no file identity) — this is
/// what the crate's own inline tests use, since they never need to
/// disambiguate which file a span came from. The real compile pipeline
/// (`Env::build`) uses [`token_stream_with_file`] instead, which attaches
/// each file's interned `rel_path` to every span from the moment it's
/// created.
#[must_use]
pub fn token_stream(
    source: &str,
) -> impl ValueInput<'_, Span = SimpleSpan, Token = Token<'_>> + '_ {
    Stream::from_iter(lex(source)).map((0..source.len()).into(), |(t, s): (_, _)| (t, s))
}

/// Lex source text into an iterator of spanned tokens, with every span
/// tagged with the originating file's interned `rel_path`. Same shape as
/// [`lex`], for the real compile pipeline instead of tests.
pub fn lex_with_file(source: &str, file: Spur) -> impl Iterator<Item = (Token<'_>, Span)> + '_ {
    Token::lexer(source).spanned().map(move |(result, span)| {
        (result.unwrap_or(Token::Error), Span::new(file, span))
    })
}

/// [`token_stream`], but every span carries `file` (the originating file's
/// interned `rel_path`) as its context — used by the real compile
/// pipeline so later stages (typechecker, lowering) can report which file
/// an error came from.
#[must_use]
pub fn token_stream_with_file(
    source: &str,
    file: Spur,
) -> impl ValueInput<'_, Span = Span, Token = Token<'_>> + '_ {
    Stream::from_iter(lex_with_file(source, file))
        .map(Span::new(file, 0..source.len()), |(t, s): (_, _)| (t, s))
}

/// Human-readable display for tokens, used in error messages.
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
            Token::Fork => write!(f, "'fork'"),
            Token::If => write!(f, "'if'"),
            Token::Impl => write!(f, "'impl'"),
            Token::Import => write!(f, "'import'"),
            Token::Layout => write!(f, "'layout'"),
            Token::On => write!(f, "'on'"),
            Token::Or => write!(f, "'or'"),
            Token::And => write!(f, "'and'"),
            Token::Pub => write!(f, "'pub'"),
            Token::Route => write!(f, "'route'"),
            Token::Send => write!(f, "'send'"),
            Token::State => write!(f, "'state'"),
            Token::Intrinsic => write!(f, "'intrinsic'"),
            Token::Launch => write!(f, "'launch'"),
            Token::True => write!(f, "'true'"),
            Token::Pound => write!(f, "'#'"),
            Token::LeftBracket => write!(f, "'['"),
            Token::RightBracket => write!(f, "']'"),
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
            Token::Semicolon => write!(f, "';'"),
            Token::Star => write!(f, "'*'"),
            Token::Int(n) => write!(f, "integer '{n}'"),
            Token::String(s) => write!(f, "string \"{s}\""),
            Token::Char(c) => write!(f, "char '{c}'"),
            Token::Ident(s) => write!(f, "identifier '{s}'"),
            Token::Error => write!(f, "unexpected character"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(source: &str) -> Vec<Token<'_>> {
        lex(source).map(|(tok, _)| tok).collect()
    }

    #[test]
    fn test_keywords() {
        let tokens = collect(
            "actor automation composite const do else false for fork if impl import intrinsic launch layout let new on or and proc pub route send start startup state true",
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
                Token::Fork,
                Token::If,
                Token::Impl,
                Token::Import,
                Token::Intrinsic,
                Token::Launch,
                Token::Layout,
                Token::Let,
                Token::New,
                Token::On,
                Token::Or,
                Token::And,
                Token::Proc,
                Token::Pub,
                Token::Route,
                Token::Send,
                Token::Start,
                Token::Startup,
                Token::State,
                Token::True,
            ]
        );
    }

    #[test]
    fn test_punctuation() {
        let tokens = collect("# [ ] { } ( ) , : = . => :: ; + - == != < > <= >=");
        assert_eq!(
            tokens,
            vec![
                Token::Pound,
                Token::LeftBracket,
                Token::RightBracket,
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
        let tokens: Vec<_> = lex("@$~").collect();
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
        assert_eq!(Token::Pound.to_string(), "'#'");
        assert_eq!(Token::LeftBracket.to_string(), "'['");
        assert_eq!(Token::RightBracket.to_string(), "']'");
        assert_eq!(Token::Intrinsic.to_string(), "'intrinsic'");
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

    // --- Phase 14: LexError type tests (RED phase) ---

    #[test]
    fn test_lex_error_kind_display() {
        // LexErrorKind::InvalidCharacter should display as something meaningful
        let kind = LexErrorKind::InvalidCharacter;
        let display = format!("{kind}");
        assert!(!display.is_empty(), "Display should produce a non-empty string");
        assert_ne!(display, "InvalidCharacter", "Display should be human-readable, not just the variant name");
    }

    #[test]
    fn test_lex_error_has_span_and_kind() {
        let err = LexError {
            span: (0..1).into(),
            kind: LexErrorKind::InvalidCharacter,
        };
        assert_eq!(err.span, (0..1).into());
        assert_eq!(err.kind, LexErrorKind::InvalidCharacter);
    }

    #[test]
    fn test_lex_with_errors_returns_errors_on_bad_input() {
        let result = lex_with_errors("@");
        match result {
            Err(errors) => {
                assert_eq!(errors.len(), 1, "Should have exactly one error");
                assert_eq!(errors[0].span, (0..1).into());
                assert_eq!(errors[0].kind, LexErrorKind::InvalidCharacter);
            }
            Ok(_) => panic!("Expected Err for bad input '@', got Ok"),
        }
    }

    #[test]
    fn test_lex_with_errors_returns_ok_on_valid_input() {
        let result = lex_with_errors("42");
        match result {
            Ok(tokens) => {
                assert_eq!(tokens.len(), 1);
                assert_eq!(tokens[0], (Token::Int(42), (0..2).into()));
            }
            Err(errors) => {
                panic!("Expected Ok for valid input '42', got Err with {} errors", errors.len());
            }
        }
    }

    #[test]
    fn test_lex_with_errors_multiple_errors() {
        let result = lex_with_errors("@$~");
        match result {
            Err(errors) => {
                assert_eq!(errors.len(), 3, "Should have exactly three errors");
                assert_eq!(errors[0].span, (0..1).into());
                assert_eq!(errors[0].kind, LexErrorKind::InvalidCharacter);
                assert_eq!(errors[1].span, (1..2).into());
                assert_eq!(errors[1].kind, LexErrorKind::InvalidCharacter);
                assert_eq!(errors[2].span, (2..3).into());
                assert_eq!(errors[2].kind, LexErrorKind::InvalidCharacter);
            }
            Ok(_) => panic!("Expected Err for bad input '@#$', got Ok"),
        }
    }

    #[test]
    fn test_lex_backward_compatible() {
        // lex() should still work and return Token::Error for bad input
        let tokens: Vec<_> = lex("@").collect();
        assert_eq!(tokens, vec![(Token::Error, (0..1).into())]);
    }
}

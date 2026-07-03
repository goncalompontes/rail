//! Resolution error types for Rail programs.
//!
//! Defines [`ResolvedDef`], [`ResolutionError`], and [`ResolutionErrorKind`]
//! used by [`super::resolver::Resolver`] during name resolution.

use std::{collections::HashMap, fmt, path::PathBuf};

use lasso::Spur;

use chumsky::span::SimpleSpan;

use crate::parser::NodeId;

// ── ResolvedDef ────────────────────────────────────────────

/// what a name resolved to.
///
/// each variant stores the `NodeId` of the *defining* node (the place
/// where the name was introduced), so the type checker can look up
/// the full definition tree from a single id.
///
/// `Builtin` represents Int / Bool etc. — types known to the compiler
/// that don't have a user-visible definition in any module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedDef {
    Proc(NodeId),
    Composite(NodeId),
    Binding(NodeId),
    Param(NodeId),
    CompositeField(NodeId),
    State(NodeId),
    Builtin,
}

// ── ResolutionError ───────────────────────────────────────

/// a single resolution error — no spans attached yet, just the kind.
/// session.rs converts these to ariadne reports (or strings) later.
#[derive(Debug, Clone)]
pub struct ResolutionError {
    pub kind: ResolutionErrorKind,
    pub span: SimpleSpan,
}

#[derive(Debug, Clone)]
pub enum ResolutionErrorKind {
    /// a name could not be found in any scope.
    UnresolvedName(Spur),
    /// import creates a cycle: A imports B which (transitively) imports A.
    CircularImport(PathBuf),
    /// import path does not exist on disk.
    ModuleNotFound(PathBuf),
    /// the imported file could not be parsed.
    ParseError(String, Option<SimpleSpan>),
    /// import selected a name that is not `pub` in the source module.
    PrivateImport(Spur),
}

impl fmt::Display for ResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ResolutionErrorKind::UnresolvedName(name) => {
                write!(
                    f,
                    "unresolved name `{}` at {:?}",
                    crate::interner::resolve(*name),
                    self.span
                )
            }
            ResolutionErrorKind::CircularImport(path) => {
                write!(f, "circular import: `{}` at {:?}", path.display(), self.span)
            }
            ResolutionErrorKind::ModuleNotFound(path) => {
                write!(
                    f,
                    "module not found: `{}` at {:?}",
                    path.display(),
                    self.span
                )
            }
            ResolutionErrorKind::ParseError(msg, Some(span)) => {
                write!(f, "parse error at {span:?}: {msg}")
            }
            ResolutionErrorKind::ParseError(msg, None) => {
                write!(f, "parse error: {msg}")
            }
            ResolutionErrorKind::PrivateImport(name) => {
                write!(
                    f,
                    "private import `{}` at {:?}",
                    crate::interner::resolve(*name),
                    self.span
                )
            }
        }
    }
}

impl std::error::Error for ResolutionError {}

/// The resolution result type alias — maps every name-use `NodeId` to its
/// definition.
pub type ResolutionMap = HashMap<NodeId, ResolvedDef>;

// ── tests ──────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use chumsky::span::{SimpleSpan, Span};

    #[test]
    fn test_parse_error_carries_span() {
        let err = ResolutionError {
            kind: ResolutionErrorKind::ParseError("bad token".into(), Some(SimpleSpan::new((), 0..5))),
            span: SimpleSpan::new((), 0..0),
        };
        match &err.kind {
            ResolutionErrorKind::ParseError(msg, span) => {
                assert_eq!(msg, "bad token");
                assert!(span.is_some());
                let s = span.unwrap();
                assert_eq!(s.start, 0);
                assert_eq!(s.end, 5);
            }
            _ => panic!("expected ParseError variant"),
        }
    }

    #[test]
    fn test_parse_error_display_with_span() {
        let err = ResolutionError {
            kind: ResolutionErrorKind::ParseError("unexpected eof".into(), Some(SimpleSpan::new((), 3..8))),
            span: SimpleSpan::new((), 0..0),
        };
        let display = err.to_string();
        // Display should include the span range (3..8)
        assert!(
            display.contains("3..8") || display.contains("3") || display.contains("8"),
            "Display for ParseError with span should mention the span range, got: {display}"
        );
    }

    #[test]
    fn test_parse_error_display_without_span() {
        let err = ResolutionError {
            kind: ResolutionErrorKind::ParseError("syntax error".into(), None),
            span: SimpleSpan::new((), 0..0),
        };
        let display = err.to_string();
        assert!(
            display.contains("syntax error"),
            "Display for ParseError without span should still contain the message, got: {display}"
        );
        assert!(
            display.contains("parse error"),
            "Display for ParseError should contain 'parse error', got: {display}"
        );
    }

    #[test]
    fn test_resolution_error_has_span() {
        let err = ResolutionError {
            kind: ResolutionErrorKind::UnresolvedName(crate::interner::intern("test_name")),
            span: (0..5).into(),
        };
        assert_eq!(err.span, (0..5).into());
        assert!(matches!(err.kind, ResolutionErrorKind::UnresolvedName(_)));
    }

    #[test]
    fn test_resolution_error_display_with_span() {
        let err = ResolutionError {
            kind: ResolutionErrorKind::UnresolvedName(crate::interner::intern("test_name")),
            span: (0..5).into(),
        };
        let display = err.to_string();
        assert!(
            display.contains("0..5") || display.contains("at 0"),
            "Display should mention the span range, got: {display}"
        );

        // Also test with a private import error and a different span
        let err2 = ResolutionError {
            kind: ResolutionErrorKind::PrivateImport(crate::interner::intern("hidden")),
            span: (10..20).into(),
        };
        let display2 = err2.to_string();
        assert!(
            display2.contains("10..20") || display2.contains("at 10"),
            "Display should mention the span range, got: {display2}"
        );
    }

    #[test]
    fn test_parse_file_preserves_error_span() {
        // Simulate what parse_file does: lex and parse invalid source,
        // converting Rich errors into ParseError with span info.
        use crate::lexer::token_stream;
        use crate::parser::{self, ParseState};
        use bumpalo::Bump;
        use chumsky::Parser;

        // Garbage input that will definitely fail to parse
        let source = "let @@@ ===  ***";
        let arena = Bump::new();
        let stream = token_stream(source);
        let mut state = ParseState::new(&arena);
        let res = parser::program::program_parser()
            .parse_with_state(stream, &mut state)
            .into_result();

        let err = res.map_err(|diags| {
            let diag = diags.into_iter().next();
            let (msg, span) = diag.map_or_else(
                || ("unknown parse error".into(), None),
                |d| (d.to_string(), Some(*d.span())),
            );
            ResolutionError {
                kind: ResolutionErrorKind::ParseError(msg, span),
                span: SimpleSpan::new((), 0..0),
            }
        });

        assert!(err.is_err(), "expected parse to fail");
        let resolution_err = err.unwrap_err();
        match &resolution_err.kind {
            ResolutionErrorKind::ParseError(_msg, span) => {
                assert!(
                    span.is_some(),
                    "ParseError from invalid input should carry a span"
                );
                let s = span.unwrap();
                // The span should point somewhere within the source
                assert!(
                    s.start < source.len(),
                    "span start {} should be within source length {}",
                    s.start,
                    source.len()
                );
                assert!(
                    s.end <= source.len(),
                    "span end {} should be within source length {}",
                    s.end,
                    source.len()
                );
            }
            _ => panic!("expected ParseError variant, got {:?}", resolution_err.kind),
        }
    }
}

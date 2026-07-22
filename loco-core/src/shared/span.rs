//! The compiler's span type — a byte range paired with the interned file
//! it came from.
//!
//! `chumsky::span::SimpleSpan<T, C>` already supports an arbitrary
//! `Context` type parameter (documented as "usually some way to uniquely
//! identify the source file a span originated in") — this module just
//! fixes that parameter to [`Spur`], the crate's existing interned-string
//! key, instead of the default `()`. Every span constructed anywhere in
//! the pipeline (lexer onward) then carries its originating file for
//! free, with no separate, parallel `file` field to keep in sync.

use std::ops::Range;

use chumsky::span::{Span as _, SimpleSpan};
use lasso::Spur;

use super::interner;

/// A byte-offset span paired with the file (interned `rel_path`) it came
/// from. This is the span type used everywhere in the pipeline — the
/// lexer, parser/AST, HIR, and all three error types.
pub type Span = SimpleSpan<usize, Spur>;

/// A placeholder file identity for spans with no real `.rail` source
/// position (e.g. a board-allocation failure that originates from
/// `hardware.toml`, not any parsed file). Interned once, so every such
/// placeholder span compares equal — rendering code can check a span's
/// file against this to skip attempting a source snippet.
#[must_use]
pub fn no_source() -> Spur {
    interner::intern("<no source>")
}

/// Builds a [`Span`] tagged with the [`no_source`] placeholder file. Used
/// wherever test/fixture code (or a genuinely file-less error, like a
/// board-allocation failure) needs *some* span value but has no real
/// parsed source to attribute it to.
#[must_use]
pub fn dummy_span(range: Range<usize>) -> Span {
    Span::new(no_source(), range)
}

/// Thin wrapper implementing `ariadne::Span`, used only at the diagnostic-
/// rendering boundary. `ariadne::Span` is a foreign trait and `Span` above
/// is a type alias for a foreign type (`chumsky::span::SimpleSpan`), so the
/// orphan rule means it can't be implemented directly on `Span` itself —
/// this local newtype is the minimal way around that, confined to the
/// rendering module rather than spreading through the whole pipeline.
#[derive(Debug, Clone, Copy)]
pub struct AriadneSpan(pub Span);

impl ariadne::Span for AriadneSpan {
    type SourceId = Spur;

    fn source(&self) -> &Spur {
        &self.0.context
    }

    fn start(&self) -> usize {
        self.0.start
    }

    fn end(&self) -> usize {
        self.0.end
    }
}

impl From<Span> for AriadneSpan {
    fn from(span: Span) -> Self {
        AriadneSpan(span)
    }
}

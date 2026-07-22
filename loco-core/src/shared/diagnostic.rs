//! Lightweight diagnostic type that bridges rail-core errors and CLI rendering.
//!
//! Each error type in the compilation pipeline (`CompileError`, `LowerError`,
//! `LexError`) can be converted into a [`Diagnostic`] via the `From` trait.
//! The CLI layer converts diagnostics into ariadne `Report`s for rich
//! terminal display via `diagnostics::render_diagnostics`.

use crate::error::{CompileError, LowerError};
use crate::parser::lexer::LexError;
use crate::shared::span::Span;

/// A lightweight diagnostic that carries a span, message, and notes.
///
/// This is the library-side representation the CLI renders via ariadne.
/// `span` carries its own file identity (see [`Span`]) — `None` only for
/// diagnostics with no real `.rail` source position at all (e.g. a
/// hardware.toml-derived allocation failure), which render as a plain
/// message with no source snippet.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub span: Option<Span>,
    pub message: String,
    pub notes: Vec<String>,
}

impl From<CompileError> for Diagnostic {
    fn from(err: CompileError) -> Self {
        Diagnostic {
            span: Some(err.span),
            message: err.to_string(),
            notes: err.notes,
        }
    }
}

impl From<LowerError> for Diagnostic {
    fn from(err: LowerError) -> Self {
        Diagnostic {
            span: Some(err.span),
            message: err.to_string(),
            notes: err.notes,
        }
    }
}

impl From<LexError> for Diagnostic {
    fn from(err: LexError) -> Self {
        Diagnostic {
            // `LexError` is only ever constructed in the crate's own
            // Context-less (`()`) tests today — it isn't wired into the
            // real per-file pipeline (parsing errors surface as
            // chumsky `Rich` errors instead) — so there's no real file
            // identity available to attach here.
            span: None,
            message: format!("{} at {:?}", err.kind, err.span),
            notes: Vec::new(),
        }
    }
}

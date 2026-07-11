//! Lightweight diagnostic type that bridges rail-core errors and CLI rendering.
//!
//! Each error type in the compilation pipeline (`CompileError`, `LowerError`,
//! `LexError`) can be converted into a [`Diagnostic`] via the `From` trait.
//! The CLI layer (railc) then converts diagnostics into ariadne `Report`s for
//! rich terminal display.

use std::ops::Range;

use crate::parser::lexer::LexError;
use crate::error::{CompileError, LowerError};

/// A lightweight diagnostic that carries a span, message, and notes.
///
/// This is the library-side representation that the CLI converts into
/// an ariadne `Report`. The span is stored as `Range<usize>` (byte-offset
/// start and end) which is compatible with both chumsky (extracted from
/// [`SimpleSpan`]) and ariadne (consumed directly by [`ariadne::Label`]).
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub span: Range<usize>,
    pub message: String,
    pub notes: Vec<String>,
}

impl From<CompileError> for Diagnostic {
    fn from(err: CompileError) -> Self {
        Diagnostic {
            span: err.span.start..err.span.end,
            message: err.to_string(),
            notes: err.notes,
        }
    }
}

impl From<LowerError> for Diagnostic {
    fn from(err: LowerError) -> Self {
        Diagnostic {
            span: err.span.start..err.span.end,
            message: err.to_string(),
            notes: err.notes,
        }
    }
}

impl From<LexError> for Diagnostic {
    fn from(err: LexError) -> Self {
        Diagnostic {
            span: err.span.start..err.span.end,
            message: format!("{} at {:?}", err.kind, err.span),
            notes: Vec::new(),
        }
    }
}

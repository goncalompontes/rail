//! Lightweight diagnostic type that bridges rail-core errors and CLI rendering.
//!
//! Each error type in the compilation pipeline (`ResolutionError`, `TypeError`,
//! `LowerError`, `LexError`) can be converted into a [`Diagnostic`] via the
//! `From` trait. The CLI layer (railc) then converts diagnostics into
//! ariadne `Report`s for rich terminal display.

use std::ops::Range;

use crate::lexer::LexError;
use crate::optimizer::types::LowerError;
use crate::semantic::resolution::ResolutionError;
use crate::recode::error::CompileError;
use crate::semantic::type_check::TypeError;

/// A lightweight diagnostic that carries a span, message, and notes.
///
/// This is the library-side representation that the CLI converts into
/// an ariadne `Report`. The span is stored as `Range<usize>` (byte-offset
/// start and end) which is compatible with both chumsky (extracted from
/// [`SimpleSpan`]) and ariadne (consumed directly by [`ariadne::Label`]).
#[derive(Debug)]
pub struct Diagnostic {
    pub span: Range<usize>,
    pub message: String,
    pub notes: Vec<String>,
}

impl From<ResolutionError> for Diagnostic {
    fn from(err: ResolutionError) -> Self {
        Diagnostic {
            span: err.span.start..err.span.end,
            message: err.to_string(),
            notes: Vec::new(),
        }
    }
}

impl From<TypeError<'_>> for Diagnostic {
    fn from(err: TypeError<'_>) -> Self {
        Diagnostic {
            span: err.span.start..err.span.end,
            message: err.to_string(),
            notes: Vec::new(),
        }
    }
}

impl From<LowerError> for Diagnostic {
    fn from(err: LowerError) -> Self {
        Diagnostic {
            span: err.span.map_or(0..0, |s| s.start..s.end),
            message: err.to_string(),
            notes: Vec::new(),
        }
    }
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

impl From<LexError> for Diagnostic {
    fn from(err: LexError) -> Self {
        Diagnostic {
            span: err.span.start..err.span.end,
            message: format!("{} at {:?}", err.kind, err.span),
            notes: Vec::new(),
        }
    }
}

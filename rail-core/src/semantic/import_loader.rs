//! Module loading: parsing `.rail` files from disk and tracking loaded modules.
//!
//! Provides [`ModuleData`] for caching loaded module exports and [`parse_file`]
//! for reading and parsing a single `.rail` file.

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::Path,
};

use bumpalo::Bump;
use chumsky::span::{SimpleSpan, Span};
use chumsky::Parser;
use lasso::Spur;

use crate::{
    ast::Program,
    lexer,
    parser::{self, ParseState},
};

use super::resolution_error::{ResolutionError, ResolutionErrorKind, ResolvedDef};

/// cached data about a single loaded module (.rail file).
#[derive(Debug)]
pub struct ModuleData<'bump> {
    pub program: &'bump Program<'bump>,
    /// set of `pub` names that other modules can import.
    pub exports: HashSet<Spur>,
    /// same as `exports` but also carries the resolvedef for each name,
    /// so importing modules can copy the def directly into their ribs.
    pub export_defs: HashMap<Spur, ResolvedDef>,
}

/// parse a single `.rail` file from disk.
///
/// `pub(crate)` so that `session.rs` can reuse this for the main file,
/// avoiding a duplicate of the same parsing logic.
pub(crate) fn parse_file<'ast>(
    path: &Path,
    arena: &'ast Bump,
) -> Result<&'ast Program<'ast>, ResolutionError> {
    let mut buffer = String::new();
    match File::open(path).and_then(|mut file| file.read_to_string(&mut buffer)) {
        Ok(_) => {}
        Err(_) => {
            return Err(ResolutionError {
                kind: ResolutionErrorKind::ModuleNotFound(path.into()),
                span: SimpleSpan::new((), 0..0),
            });
        }
    }

    let stream = lexer::token_stream(&buffer);
    let mut state = ParseState::new(arena);
    let res = parser::program::program_parser()
        .parse_with_state(stream, &mut state)
        .into_result();
    res.map_err(|diags| {
        let diag = diags.into_iter().next();
        let (msg, span) = diag
            .as_ref()
            .map_or_else(|| ("unknown parse error".into(), None), |d| (d.to_string(), Some(d.span())));
        ResolutionError {
            kind: ResolutionErrorKind::ParseError(msg, span.copied()),
            span: SimpleSpan::new((), 0..0),
        }
    })
}

// ── tests ──────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_parse_file_nonexistent() {
        let arena = Bump::new();
        let result = parse_file(Path::new("/nonexistent/path.rail"), &arena);
        assert!(result.is_err(), "expected error for non-existent file");
        let err = result.unwrap_err();
        assert!(
            matches!(
                err.kind,
                ResolutionErrorKind::ModuleNotFound(_)
            ),
            "expected ModuleNotFound, got {err:?}"
        );
    }

    #[test]
    fn test_parse_file_invalid_extension() {
        let arena = Bump::new();
        let result = parse_file(Path::new("/nonexistent/file.txt"), &arena);
        assert!(result.is_err(), "expected error for non-existent file");
        // Should still be ModuleNotFound since the file doesn't exist
        let err = result.unwrap_err();
        assert!(
            matches!(
                err.kind,
                ResolutionErrorKind::ModuleNotFound(_)
            ),
            "expected ModuleNotFound, got {err:?}"
        );
    }
}

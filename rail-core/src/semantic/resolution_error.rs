//! Resolution error types for Rail programs.
//!
//! Defines [`ResolvedDef`], [`ResolutionError`], and [`ResolutionErrorKind`]
//! used by [`super::resolver::Resolver`] during name resolution.

use std::{collections::HashMap, fmt, path::PathBuf};

use lasso::Spur;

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
#[derive(Debug)]
pub struct ResolutionError {
    pub kind: ResolutionErrorKind,
}

#[derive(Debug)]
pub enum ResolutionErrorKind {
    /// a name could not be found in any scope.
    UnresolvedName(Spur),
    /// import creates a cycle: A imports B which (transitively) imports A.
    CircularImport(PathBuf),
    /// import path does not exist on disk.
    ModuleNotFound(PathBuf),
    /// the imported file could not be parsed.
    ParseError(String),
    /// import selected a name that is not `pub` in the source module.
    PrivateImport(Spur),
}

impl fmt::Display for ResolutionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ResolutionErrorKind::UnresolvedName(name) => {
                write!(f, "unresolved name `{}`", crate::interner::resolve(*name))
            }
            ResolutionErrorKind::CircularImport(path) => {
                write!(f, "circular import: `{}`", path.display())
            }
            ResolutionErrorKind::ModuleNotFound(path) => {
                write!(f, "module not found: `{}`", path.display())
            }
            ResolutionErrorKind::ParseError(msg) => {
                write!(f, "parse error: {msg}")
            }
            ResolutionErrorKind::PrivateImport(name) => {
                write!(f, "private import `{}`", crate::interner::resolve(*name))
            }
        }
    }
}

impl std::error::Error for ResolutionError {}

/// The resolution result type alias — maps every name-use `NodeId` to its
/// definition.
pub type ResolutionMap = HashMap<NodeId, ResolvedDef>;

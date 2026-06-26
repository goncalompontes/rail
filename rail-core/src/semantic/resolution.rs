//! Name resolution: mapping every identifier to its definition.
//!
//! The architecture follows rustc's approach:
//!
//! 1. **two-phase resolution** — phase 1 loads all imported modules and
//!    collects their exports. phase 2 walks the AST top-down, maintaining
//!    per-namespace scope stacks (`Rib`s), and resolves every name use.
//!
//! 2. **per-namespace ribs** — separate scope stacks for types, values,
//!    and state names. a name in the type namespace (`Signal`, `Sensor`)
//!    does not clash with the same name in the value namespace (`let signal`).
//!    this is the same design as rustc's `Namespace` enum.
//!
//! 3. **rib = a single scope** — every scope boundary (block, proc, composite,
//!    actor) pushes a new `Rib` onto the relevant namespace stacks. name lookup
//!    walks the rib stack from innermost to outermost, stopping at the first hit.
//!    shadowing is automatic: an inner rib shadows outer names.
//!
//! output is a `HashMap<NodeId, ResolvedDef>` mapping every name-use `NodeId`
//! to the definition it resolved to. the type checker later reads this map to
//! know what kind of thing each name refers to.
//!
//! This module is split across:
//! - [`super::resolver`] — `Resolver` struct, main resolution logic, tests
//! - [`super::scope`] — `Rib` (per-namespace scope) type
//! - [`super::resolution_error`] — `ResolvedDef`, `ResolutionError`, `ResolutionErrorKind`
//! - [`super::import_loader`] — `ModuleData`, `parse_file`
//!
//! These docs remain in `resolution.rs` (the re-export hub) so the original
//! import path `crate::semantic::resolution::*` still provides the docs.

pub use super::import_loader::ModuleData;
pub(crate) use super::import_loader::parse_file;
pub use super::resolution_error::{ResolutionError, ResolutionErrorKind, ResolvedDef};
pub use super::resolver::Resolver;

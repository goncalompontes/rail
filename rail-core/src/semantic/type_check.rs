//! Type checking for Rail programs — re-exports from submodules.
//!
//! This module is split across:
//! - [`super::checker`] — `TypeChecker` struct, type inference, program checking
//! - [`super::type_builder`] — Ty/TyKind, `TypeInterner`, type construction
//! - [`super::error`] — TypeError/TypeErrorKind types

pub use super::checker::*;
pub use super::error::*;
pub use super::type_builder::*;

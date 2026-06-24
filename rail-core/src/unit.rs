//! Runtime unit type and helper utilities.
//!
//! This module provides the runtime representation of the Rail `Unit` type
//! (equivalent to `()` in Rust or `Void` in some other languages).
//!
//! At present this module is a placeholder — the type checker handles `Unit`
//! internally via [`TyKind::Unit`](crate::semantic::type_check::TyKind::Unit),
//! and no additional runtime support is needed until codegen.

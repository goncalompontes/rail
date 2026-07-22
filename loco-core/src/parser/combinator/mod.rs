//! Chumsky-based parser combinators.
//!
//! Each sub-module implements one grammar production.

pub use super::{BoxedParser, Error, Extra, MapExtra, NodeId, NodeIdGen, ParseState};

pub(super) mod util;

pub mod expr;
pub mod stmt;

pub mod actor;
pub mod automation;
pub mod binding;
pub mod composite;
pub mod event_handler;
pub mod import;
pub mod proc;
pub mod program;
pub mod route;
pub mod startup;
pub mod types;

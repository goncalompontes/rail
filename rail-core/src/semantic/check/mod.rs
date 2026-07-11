//! Semantic analysis checks — type checking, name resolution, and HIR building.
pub mod builder;
pub mod ctx;
pub mod module_tree;
pub mod namespace;
pub mod resolve;
pub mod rib;
pub mod store;
pub mod typechecker;

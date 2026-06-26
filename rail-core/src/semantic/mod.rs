//! Semantic analysis: name resolution, type checking, and HIR construction.
//!
//! This module contains the compiler passes that operate on the parsed AST
//! (produced by [`crate::parser`]) to produce a typed program ready for
//! code generation. The pipeline is:
//!
//! 1. **Name resolution** ([`resolution`]) — maps every name-use to its
//!    definition. Discovers module imports and builds per-namespace scope
//!    stacks (ribs) for types, values, and state names.
//! 2. **Type checking** ([`type_check`]) — verifies type consistency for all
//!    expressions, validates call arguments, and checks return-type annotations.
//! 3. **HIR lowering** — during type checking, the checker simultaneously
//!    builds a [`hir::HirProgram`] with types embedded directly on each node.
//!
//! The orchestration lives in [`session::Session::compile`], which chains
//! these passes and surfaces the final [`session::CompileOutput`].

pub mod hir;
pub mod ir;
pub mod resolution;
pub mod session;
pub mod type_check;

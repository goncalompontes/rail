//! Optimization and intermediate representation passes.
//!
//! This module hosts MIR (Mid-level Intermediate Representation) types,
//! HIR-to-MIR lowering, and future optimization passes (constant folding,
//! propagation, etc.).

pub mod intrinsic;
pub mod mir;
pub mod passes;
pub mod types;

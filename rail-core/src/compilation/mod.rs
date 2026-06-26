//! Compilation pipeline — orchestrates the compiler stages.
//!
//! The central type is [`CompilationUnit`], which runs a configurable
//! subset of the compilation pipeline based on a [`StageSet`] bitflag.
//! Each stage is gated: `if stages.contains(StageSet::CODEGEN) { ... }`.

pub mod unit;

pub use unit::{CompilationUnit, StageSet};

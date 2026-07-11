//! # Rail Core
//!
//! A compiler for the Rail DSL, targeting DCC-EX `CommandStation` EXRAIL.
//!
//! The compilation pipeline:
//! 1. **Lexer** — tokenizes Rail source into tokens
//! 2. **Parser** — parses tokens into an arena-allocated AST
//! 3. **Env Build** — name resolution + module loading + prelude injection
//! 4. **Type Checker** — checks types and produces type snapshots
//! 5. **HIR Construction** — builds the HIR program from typed AST
//! 6. **HW Allocation** — assigns VPINs to device definitions
//! 7. **Optimization** — constant folding, dead code elimination
//! 8. **EXRAIL Lowering** — lowers HIR to EXRAIL instructions
//!
//! ## Modules
//!
//! - [`parser::ast`] — AST type definitions (arena-allocated)
//! - [`parser::lexer`] — tokenizer
//! - [`parser::combinator`] — chumsky-based parser combinators
//! - [`parser::pretty`] — AST pretty printer
//! - [`shared::interner`] — global string interner
//! - [`shared::diagnostic`] — lightweight diagnostic types
//! - [`compile`] — top-level compilation entry point
//! - [`error`] — compilation error types
//! - [`core`] — core ID types (Id, IdVec, IdMap)
//! - [`semantic`] — environment, HIR types, type checking
//! - [`optimizer`] — optimization passes and driver
//! - [`codegen`] — EXRAIL lowering, rendering, hardware allocation
//! - [`unit`] — unit tests and test utilities

// Enable pedantic clippy lints for high code quality
#![warn(clippy::pedantic)]
// Suppress lints that are too noisy for compiler code
#![allow(
    clippy::too_many_lines,        // compiler functions are inherently long
    clippy::module_name_repetitions, // rail-core naming is fine
    clippy::similar_names,          // overly strict for short variables
    clippy::cast_possible_truncation, // necessary for usize→u32 conversions
    clippy::cast_sign_loss,         // necessary for some conversions
    clippy::cast_precision_loss,    // necessary for int→float conversions
)]

/// Chumsky-based parser combinators (includes AST, lexer, pretty printer).
pub mod parser;
/// Shared utilities (diagnostics, interner).
pub mod shared;
/// Standard library — embedded prelude source and built-in definitions.
pub mod stdlib;
/// Compilation pipeline modules.
pub mod codegen;
pub mod compile;
pub mod core;
pub mod error;
pub mod optimizer;
pub mod semantic;
/// Unit tests and test utilities.
pub mod unit;

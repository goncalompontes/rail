//! # Rail Core
//!
//! A compiler for the Rail DSL, targeting DCC-EX `CommandStation` EXRAIL.
//!
//! The compilation pipeline:
//! 1. **Lexer** — tokenizes Rail source into tokens
//! 2. **Parser** — parses tokens into an arena-allocated AST
//! 3. **Name Resolution** — resolves all name references to their definitions
//! 4. **Type Checker** — checks types and produces HIR
//! 5. **MIR Lowering** — lowers HIR to a CFG-based MIR
//! 6. **Optimization** — constant folding, propagation, dead code elimination
//! 7. **Codegen** — (planned) EXRAIL output
//!
//! ## Modules
//!
//! - [`ast`] — AST type definitions (arena-allocated)
//! - [`interner`] — global string interner
//! - [`lexer`] — tokenizer
//! - [`parser`] — chumsky-based parser combinators
//! - [`semantic`] — name resolution, type checking, HIR
//! - [`optimizer`] — MIR types, lowering, and optimization passes
//! - [`pretty`] — AST pretty printer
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

/// AST type definitions (arena-allocated).
pub mod ast;
/// Code generation modules (EXRAIL output).
pub mod codegen;
/// Lightweight diagnostic types that bridge compiler errors and CLI rendering.
pub mod diagnostic;
/// Global string interner backed by [`lasso`].
pub mod interner;
/// Tokenizer and lexer.
pub mod lexer;
/// MIR types, lowering, and optimization passes.
pub mod optimizer;
/// Chumsky-based parser combinators.
pub mod parser;
/// AST pretty printer.
pub mod pretty;
/// Name resolution, type checking, HIR.
pub mod semantic;
/// Standard library — embedded prelude source and built-in definitions.
pub mod stdlib;
/// Unit tests and test utilities.
pub mod unit;

pub mod recode;

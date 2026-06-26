//! # Rail Core
//!
//! A compiler for the Rail DSL, targeting DCC-EX `CommandStation` EXRAIL.
//!
//! the compilation pipeline:
//! 1. **Lexer** — tokenizes Rail source text into a stream of [`Token`](lexer::Token)s
//! 2. **Parser** — consumes tokens via chumsky combinators, producing an arena-allocated AST ([`Program`](ast::Program))
//! 3. **Name Resolution** — resolves every name reference to its defining [`NodeId`](parser::NodeId) using rib stacks
//! 4. **Type Checker** — validates types and produces HIR (high-level IR)
//! 5. **MIR Lowering** — transforms HIR into a CFG-based MIR (mid-level IR)
//! 6. **Optimization** — constant folding, propagation, dead code elimination on MIR
//! 7. **Codegen** — (planned) emits EXRAIL commands for DCC-EX
//!
//! ## Modules
//!
//! - [`ast`] — AST type definitions (arena-allocated via [`bumpalo`])
//! - [`interner`] — global string interner backed by [`lasso`]
//! - [`lexer`] — tokenizer built on [`logos`]
//! - [`parser`] — chumsky-based parser combinators and [`NodeId`](parser::NodeId) generation
//! - [`semantic`] — name resolution, type checking, HIR construction
//! - [`optimizer`] — MIR types, lowering passes, and optimization passes
//! - [`pretty`] — AST pretty printer with indentation support
//! - [`unit`] — runtime unit type helpers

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

/// ast type definitions, arena-allocated via [`bumpalo::Bump`].
///
/// every node carries a span (defaults to [`SimpleSpan`](chumsky::span::SimpleSpan))
/// and a [`NodeId`](parser::NodeId) for side-table indexing.
pub mod ast;

/// global string interner backed by [`lasso::ThreadedRodeo`].
///
/// all identifiers and string literals are interned to [`Spur`](lasso::Spur)
/// handles for fast equality and memory efficiency.
pub mod interner;

/// tokenizer built on [`logos`].
///
/// produces a stream of spanned [`Token`](lexer::Token) values consumed by the parser.
pub mod lexer;

/// mir types, lowering passes, and optimization passes (constant folding,
/// propagation, dead code elimination).
pub mod optimizer;

/// chumsky-based parser combinators and [`NodeId`](parser::NodeId) generation.
pub mod parser;

/// ast pretty printer with configurable indentation.
pub mod pretty;

/// name resolution, type checking, and hir construction.
pub mod semantic;

/// runtime unit type helpers.
pub mod unit;

/// compilation pipeline — gated by [`compilation::StageSet`].
pub mod compilation;

/// codegen — emits EXRAIL commands for DCC-EX `CommandStation`.
pub mod codegen;

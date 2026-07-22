//! # Loco Core — DSL Compiler for Model Railroad Automation
//!
//! A compiler for the Loco DSL, targeting DCC-EX CommandStation EXRAIL.
//! Compiles Rail source files into C++ headers for model railroad control.
//!
//! ## Pipeline
//!
//! 1. **Lexer** — tokenizes Rail source into tokens
//! 2. **Parser** — parses tokens into an arena-allocated AST
//! 3. **Env Build** — name resolution + module loading + prelude injection
//! 4. **Type Checker** — checks types and produces type snapshots
//! 5. **HIR Construction** — builds the HIR program from typed AST
//! 6. **Optimization** — constant folding, specialization, inlining, DCE
//! 7. **EXRAIL Lowering** — lowers HIR to EXRAIL instructions
//! 8. **C++ Rendering** — generates `myAutomation.h` header output
//!
//! ## Module Overview
//!
//! | Module | Description |
//! |--------|-------------|
//! | `compile` | Top-level entry point (`Session::compile()`) |
//! | `parser` | Lexer, AST types, parser combinators, pretty printer |
//! | `semantic` | Name resolution, type checking, HIR construction |
//! | `optimizer` | Optimization passes (const folding, DCE, inlining) |
//! | `codegen` | EXRAIL lowering, C++ rendering, hardware config |
//! | `core` | Foundational types (`Id`, `IdVec`, `IdMap`) |
//! | `error` | Compiler error types (`CompileError`, `LowerError`) |
//! | `shared` | Diagnostics and string interner |
//! | `stdlib` | Embedded standard library files |
//! | `unit` | Test utilities |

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
/// Ariadne-based diagnostic rendering (span-accurate, multi-file-aware).
pub mod diagnostics;
pub mod error;
pub mod optimizer;
pub mod semantic;
/// Unit tests and test utilities.
pub mod unit;

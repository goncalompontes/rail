//! railc — the Rail compiler CLI library.
//!
//! This crate is the command-line interface for the Rail language compiler.
//! It links the [`rail_core`](rail_core) library (lexer, parser, semantic
//! analysis, MIR, optimizer) with a binary entry point in `main.rs`.
//!
//! Currently the library surface is minimal; additional CLI subcommands and
//! compilation pipelines will be added as the compiler matures.

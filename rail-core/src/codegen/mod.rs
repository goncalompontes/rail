//! EXRAIL code generation — types, lowering, and output.
//!
//! This module contains the typed intermediate representation (IR) for EXRAIL
//! and the passes that lower Rail MIR into it.

pub mod emit;
pub mod exrail;
pub mod lower;
pub mod verify;

//! E2E integration tests for the Rail compiler.
//!
//! These tests exercise the full compilation pipeline end-to-end and
//! verify EXRAIL output for various Rail source programs.

#[path = "e2e/helpers.rs"]
mod helpers;
#[path = "e2e/working.rs"]
pub mod working;
#[cfg(feature = "e2e-compat")]
#[path = "e2e/compatibility.rs"]
pub mod compatibility;

//! Hardware configuration — board types, pin allocation, and TOML config parsing.
pub mod config;
pub mod allocator;

pub use config::*;
pub use allocator::*;

//! Optimization passes — individual transformation passes for the HIR fixpoint loop.
pub mod allocate;
pub mod const_fold;
pub mod dce;
pub mod inline;
pub mod specialize;
mod walk;

pub use self::specialize::MonoCtx;

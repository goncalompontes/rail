//! Optimization passes — individual transformation passes for the HIR fixpoint loop.
pub mod allocate;
pub mod const_fold;
pub mod dce;
pub mod inline;
pub mod specialize;

use crate::semantic::ir::program::HirProgram;

pub use self::specialize::MonoCtx;

pub fn run_all(program: &mut HirProgram) {
    let mut mono = MonoCtx::new();
    loop {
        let mut changed = false;
        changed |= const_fold::apply(program);
        changed |= specialize::apply(program, &mut mono);
        changed |= inline::apply(program);
        changed |= dce::apply(program);
        if !changed {
            break;
        }
    }
}

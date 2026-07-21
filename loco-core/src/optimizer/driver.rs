//! Optimization driver — runs the fixed-point optimization loop over all passes.
use crate::semantic::ir::program::HirProgram;
use crate::optimizer::passes::{self, specialize::MonoCtx};

/// HIR optimizer: runs all middle-end passes in a fixed-point loop.
///
/// Owns the `HirProgram` and persistent pass state (e.g. specialization cache)
/// so that repeated optimization runs can reuse previous results.
pub struct Optimizer {
    pub program: HirProgram,
    mono: MonoCtx,
}

impl Optimizer {
    pub fn new(program: HirProgram) -> Self {
        Self {
            program,
            mono: MonoCtx::new(),
        }
    }

    pub fn optimize(&mut self) {
        for _ in 0..20 {
            let mut changed = false;
            changed |= passes::const_fold::apply(&mut self.program);
            changed |= passes::specialize::apply(&mut self.program, &mut self.mono);
            changed |= passes::inline::apply(&mut self.program);
            changed |= passes::dce::apply(&mut self.program);
            if !changed {
                break;
            }
        }
    }

    pub fn into_program(self) -> HirProgram {
        self.program
    }
}

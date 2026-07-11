//! Procedure inlining pass — replaces call sites with callee bodies when profitable.
use crate::semantic::ir::program::HirProgram;

pub fn apply(_program: &mut HirProgram) -> bool {
    false
}

//! the `Session` — orchestrator for the full compilation pipeline.
//!
//! in rustc terms this is analogous to the query system: it owns the
//! top-level flow (parse → resolve → type-check → monomorphize → codegen)
//! and delegates each phase to a dedicated pass.
//!
//! currently only parsing and name resolution are wired up. each phase
//! is decoupled from the others: `Session::compile` calls `Resolver::resolve`,
//! and the resolver knows nothing about `Session`. this makes it easy to
//! test passes in isolation and to add new passes later.

use std::fmt;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use bumpalo::Bump;

use crate::ast::Program;
use crate::compilation::{CompilationUnit, StageSet};
use crate::optimizer::mir::LowerError;
use crate::parser::NodeId;

use super::hir::HirProgram;
use super::ir::DefKind;
use super::resolution::{ModuleData, ResolutionError, ResolvedDef};
use super::type_check::TypeError;

/// the final output of a successful compilation.
///
/// * `program` — the fully parsed (but not yet type-checked) ast.
/// * `modules` — every `.rail` file that was loaded (keyed by relative path).
/// * `resolutions` — maps each name-use `NodeId` to its definition.
///   the type checker will consume this to know what kind of thing
///   each name refers to.
/// * `typed_defs` — maps each `NodeId` (definitions and use-sites) to its
///   typed [`DefKind`] (`ProcId`, `BindingId`, etc.).
/// * `hir` — the produced HIR program (if type checking succeeded).
/// * `exrail` — the generated EXRAIL output string.
pub struct CompileOutput<'bump, 'tcx> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,
    pub typed_defs: HashMap<NodeId, DefKind>,
    pub hir: HirProgram<'tcx>,
    pub exrail: String,
}

/// a compilation error — typed per-phase.
#[derive(Debug)]
pub enum CompileError<'bump> {
    Resolution(ResolutionError),
    TypeCheck(TypeError<'bump>),
    MirLower(LowerError),
}

impl fmt::Display for CompileError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Resolution(e) => write!(f, "{e}"),
            CompileError::TypeCheck(e) => write!(f, "{e}"),
            CompileError::MirLower(e) => write!(f, "{e}"),
        }
    }
}

/// the compilation session.
///
/// call `Session::new()` then `compile(source_dir, arena)`. the session
/// owns no persistent state between compilations — it's essentially a
/// namespace for the compile function.
#[derive(Debug)]
pub struct Session;

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    #[must_use]
    pub fn new() -> Self {
        Session
    }

    /// compile a rail program from a source directory.
    ///
    /// the source directory must contain a `main.rail` file. all imports
    /// are resolved relative to this directory.
    ///
    /// Delegates to [`CompilationUnit::run`] with [`StageSet::ALL`].
    ///
    /// returns `Ok(CompileOutput)` on success, `Err(CompileError)` if
    /// any phase (parsing, resolution) produces errors.
    ///
    /// # Errors
    /// Returns `CompileError` if parsing or resolution fails.
    pub fn compile<'bump>(
        &mut self,
        source_dir: &Path,
        arena: &'bump Bump,
    ) -> Result<CompileOutput<'bump, 'bump>, CompileError<'bump>> {
        let mut unit = CompilationUnit::new(source_dir);
        unit.run(StageSet::ALL, arena)
    }
}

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
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use bumpalo::Bump;

use crate::{ast::Program, parser::NodeId};

use super::hir::HirProgram;
use super::ir::DefKind;
use super::resolution::{self, ModuleData, ResolutionError, ResolvedDef, Resolver};
use super::type_check::{TypeChecker, TypeError};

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
pub struct CompileOutput<'bump, 'tcx> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,
    pub typed_defs: HashMap<NodeId, DefKind>,
    pub hir: HirProgram<'tcx>,
}

/// a compilation error — typed per-phase.
#[derive(Debug)]
pub enum CompileError<'bump> {
    Resolution(ResolutionError),
    TypeCheck(TypeError<'bump>),
}

impl fmt::Display for CompileError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Resolution(e) => write!(f, "{e}"),
            CompileError::TypeCheck(e) => write!(f, "{e}"),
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
    /// returns `Ok(CompileOutput)` on success, `Err(CompileError)` if
    /// any phase (parsing, resolution) produces errors.
    ///
    /// # Errors
    /// Returns `CompileError` if parsing or resolution fails.
    ///
    /// # Panics
    /// Panics if the error list is non-empty but contains no entries
    /// (should never happen in practice).
    pub fn compile<'bump>(
        &mut self,
        source_dir: &Path,
        arena: &'bump Bump,
    ) -> Result<CompileOutput<'bump, 'bump>, CompileError<'bump>> {
        let main_path = source_dir.join("main.rail");

        // reuse the same parse_file helper that the resolver uses for imports.
        let program =
            resolution::parse_file(&main_path, arena).map_err(CompileError::Resolution)?;

        let mut resolver = Resolver::new();
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, source_dir, arena);

        if !errors.is_empty() {
            return Err(CompileError::Resolution(
                errors.into_iter().next().expect("errors.is_empty() was false so there must be at least one error"),
            ));
        }

        // Insert main program into modules so the type checker can
        // validate calls between procs defined in the same file.
        modules.insert(
            main_path,
            resolution::ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        // Type checking pass — now returns (errors, HirProgram).
        let type_checker = TypeChecker::new(&resolutions, &modules, arena, &typed_defs);
        let (type_errors, hir) = type_checker.check_program(program);
        if !type_errors.is_empty() {
            return Err(CompileError::TypeCheck(
                type_errors
                    .into_iter()
                    .next()
                    .expect("type_errors.is_empty() was false so there must be at least one error"),
            ));
        }

        Ok(CompileOutput {
            program,
            modules,
            resolutions,
            typed_defs,
            hir,
        })
    }
}

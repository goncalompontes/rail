//! the `Session` — orchestrator for the full compilation pipeline.
//!
//! in rustc terms this is analogous to the query system: it owns the
//! top-level flow (parse → resolve → type-check → lower → codegen)
//! and delegates each phase to a dedicated pass.
//!
//! each phase is decoupled from the others: `Session::compile` calls
//! `Resolver::resolve`, and the resolver knows nothing about `Session`.
//! this makes it easy to test passes in isolation and to add new passes later.

use std::fmt;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use bumpalo::Bump;

use crate::codegen::exrail::lower::lower_program;
use crate::codegen::exrail::ir::ExrailProgram;
use crate::optimizer::mir::MirLower;
use crate::optimizer::types::LowerError;
use crate::optimizer::types::MirProgram;
use crate::{ast::Program, parser::NodeId};

use super::hir::HirProgram;
use super::import_loader;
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
/// * `mir` — the lowered MIR program (if lowering succeeded).
/// * `exrail` — the generated EXRAIL program (if codegen succeeded).
#[derive(Debug)]
pub struct CompileOutput<'bump, 'tcx> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,
    pub typed_defs: HashMap<NodeId, DefKind>,
    pub hir: HirProgram<'tcx>,
    pub mir: MirProgram<'tcx>,
    pub exrail: ExrailProgram,
}

/// a compilation error — typed per-phase.
///
/// Each variant carries a `Vec` of all errors from that phase, so clients
/// can report every diagnostic to the user in a single pass.
#[derive(Debug)]
pub enum CompileError<'bump> {
    Resolution(Vec<ResolutionError>),
    TypeCheck(Vec<TypeError<'bump>>),
    Lower(Vec<LowerError>),
}

impl fmt::Display for CompileError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CompileError::Resolution(errors) => {
                for e in errors {
                    writeln!(f, "{e}")?;
                }
                Ok(())
            }
            CompileError::TypeCheck(errors) => {
                for e in errors {
                    writeln!(f, "{e}")?;
                }
                Ok(())
            }
            CompileError::Lower(errors) => {
                for e in errors {
                    writeln!(f, "{e}")?;
                }
                Ok(())
            }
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
    /// any phase (parsing, resolution, type checking, lowering, codegen)
    /// produces errors.
    ///
    /// # Errors
    /// Returns `CompileError` if any compilation phase fails.
    pub fn compile<'bump>(
        &mut self,
        source_dir: &Path,
        arena: &'bump Bump,
    ) -> Result<CompileOutput<'bump, 'bump>, CompileError<'bump>> {
        let main_path = source_dir.join("main.rail");

        // Phase 1: Parse main.rail
        let program = resolution::parse_file(&main_path, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;

        // Phase 2: Parse and register virtual modules (stdlib files).
        // This must happen before name resolution so that
        // `import prelude::*` etc. in user code finds the pre-loaded module.
        let mut resolver = Resolver::new();

        let prelude_program = import_loader::parse_string(crate::stdlib::PRELUDE_SOURCE, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;
        resolver.register_virtual_module("prelude", prelude_program);

        let turnout_program = import_loader::parse_string(crate::stdlib::TURNOUT_SOURCE, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;
        resolver.register_virtual_module("turnout", turnout_program);

        let sensor_program = import_loader::parse_string(crate::stdlib::SENSOR_SOURCE, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;
        resolver.register_virtual_module("sensor", sensor_program);

        let signal_program = import_loader::parse_string(crate::stdlib::SIGNAL_SOURCE, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;
        resolver.register_virtual_module("signal", signal_program);

        let loco_program = import_loader::parse_string(crate::stdlib::LOCO_SOURCE, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;
        resolver.register_virtual_module("loco", loco_program);

        // Phase 3: Name resolution.
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, source_dir, arena);

        if !errors.is_empty() {
            return Err(CompileError::Resolution(errors));
        }

        // Insert main program into modules so the type checker can
        // validate calls between procs defined in the same file.
        modules.insert(
            main_path.clone(),
            resolution::ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        // Phase 4: Type checking — produces HIR.
        let mut type_checker = TypeChecker::new(&resolutions, &modules, arena, &typed_defs);
        // Register virtual module proc signatures before the main program so
        // that calls to intrinsics (e.g. `throw(1)`) resolve to known ProcData
        // entries with correct intrinsic flags.
        // Register prelude FIRST so its procs are available for type
        // checking composite method bodies. Then register composite
        // modules. Finally, re-register prelude LAST so that by_name
        // lookups in the proc_table prefer prelude free functions
        // (intrinsics) over composite methods with the same name.
        type_checker.register_foreign_module(prelude_program);
        type_checker.register_foreign_module(turnout_program);
        type_checker.register_foreign_module(sensor_program);
        type_checker.register_foreign_module(signal_program);
        type_checker.register_foreign_module(loco_program);
        type_checker.register_foreign_module(prelude_program);
        let (type_errors, hir) = type_checker.check_program(program);
        if !type_errors.is_empty() {
            return Err(CompileError::TypeCheck(type_errors));
        }

        // Phase 5: MIR lowering.
        let mut mir_lower = MirLower::new();
        let mir = mir_lower
            .lower(&hir)
            .map_err(|e| CompileError::Lower(vec![e]))?;

        // Phase 6: EXRAIL codegen.
        let exrail = lower_program(&mir).map_err(|e| CompileError::Lower(vec![e]))?;

        Ok(CompileOutput {
            program,
            modules,
            resolutions,
            typed_defs,
            hir,
            mir,
            exrail,
        })
    }
}

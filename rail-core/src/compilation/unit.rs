use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use bitflags::bitflags;
use bumpalo::Bump;

use crate::ast::Program;
use crate::codegen::lower::lower_program;
use crate::optimizer::mir::{optimize_program, MirLower, MirProgram};
use crate::parser::NodeId;
use crate::semantic::hir::HirProgram;
use crate::semantic::ir::DefKind;
use crate::semantic::resolution::{self, ModuleData, ResolvedDef, Resolver};
use crate::semantic::session::{CompileError, CompileOutput};
use crate::semantic::type_check::TypeChecker;

bitflags! {
    /// Bitflag set controlling which compilation stages run.
    ///
    /// Passed to [`CompilationUnit::run`] to select a pipeline subset.
    /// Named profiles:
    /// - [`ALL`](StageSet::ALL) — full pipeline: parse → resolve → type-check → lower → optimize → codegen
    /// - [`CHECK`](StageSet::CHECK) — parse → resolve → type-check only
    /// - [`EMIT_MIR`](StageSet::EMIT_MIR) — parse → resolve → type-check → lower MIR
    pub struct StageSet: u8 {
        /// Parse source into AST.
        const PARSE      = 0b0000_0001;
        /// Resolve names to definitions.
        const RESOLVE    = 0b0000_0010;
        /// Type-check and produce HIR.
        const TYPE_CHECK = 0b0000_0100;
        /// Lower HIR to MIR.
        const LOWER_MIR  = 0b0000_1000;
        /// Optimize MIR (folding, propagation, DCE, inlining).
        const OPTIMIZE   = 0b0001_0000;
        /// Generate EXRAIL output.
        const CODEGEN    = 0b0010_0000;
    }
}

impl StageSet {
    /// Full compilation pipeline — parse through codegen.
    pub const ALL: StageSet = StageSet::from_bits_truncate(0b0011_1111);
    /// Check only — parse through type-checking, stop before MIR.
    pub const CHECK: StageSet = StageSet::from_bits_truncate(0b0000_0111);
    /// Emit MIR — parse through MIR lowering, stop before optimization.
    pub const EMIT_MIR: StageSet = StageSet::from_bits_truncate(0b0000_1111);
}

/// A configurable compilation unit.
///
/// Controls which pipeline stages run via [`StageSet`].
pub struct CompilationUnit<'a> {
    /// The source directory containing `main.rail`.
    pub source_dir: &'a Path,
}

impl<'a> CompilationUnit<'a> {
    /// Create a new compilation unit for the given source directory.
    #[must_use]
    pub fn new(source_dir: &'a Path) -> Self {
        CompilationUnit { source_dir }
    }

    /// Run the compilation pipeline with the given stage set.
    ///
    /// Each stage is gated by the corresponding [`StageSet`] flag.
    /// Stages are executed in order: parse → resolve → type-check →
    /// lower MIR → optimize → codegen. Dependent stages require their
    /// predecessors to be enabled.
    ///
    /// # Errors
    /// Returns [`CompileError`] if any stage fails.
    ///
    /// # Panics
    /// Panics if the error list from a stage is non-empty but contains
    /// no entries (should never happen in practice).
    #[allow(clippy::needless_pass_by_value)]
    pub fn run<'bump>(
        &mut self,
        stages: StageSet,
        arena: &'bump Bump,
    ) -> Result<CompileOutput<'bump, 'bump>, CompileError<'bump>> {
        // ── Stage 1: Parse source into AST ──────────────────────────
        let program = if stages.contains(StageSet::PARSE) {
            let main_path = self.source_dir.join("main.rail");
            resolution::parse_file(&main_path, arena).map_err(CompileError::Resolution)?
        } else {
            Program::new(arena, &[])
        };

        // ── Stage 2: Name resolution ────────────────────────────────
        let mut resolutions: HashMap<NodeId, ResolvedDef> = HashMap::new();
        let mut modules: HashMap<PathBuf, ModuleData<'bump>> = HashMap::new();
        let mut typed_defs: HashMap<NodeId, DefKind> = HashMap::new();

        if stages.contains(StageSet::RESOLVE) {
            let mut resolver = Resolver::new();
            let (res, mods, errors, typed) = resolver.resolve(program, self.source_dir, arena);
            if !errors.is_empty() {
                return Err(CompileError::Resolution(
                    errors
                        .into_iter()
                        .next()
                        .expect("errors.is_empty() was false so there must be at least one error"),
                ));
            }
            resolutions = res;
            modules = mods;
            typed_defs = typed;

            // Insert main program into modules so the type checker can
            // validate calls between procs defined in the same file.
            let main_path = self.source_dir.join("main.rail");
            modules.entry(main_path).or_insert_with(|| {
                ModuleData {
                    program,
                    exports: HashSet::new(),
                    export_defs: HashMap::new(),
                }
            });
        }

        // ── Stage 3: Type checking + HIR production ─────────────────
        let mut hir = <HirProgram<'bump>>::default();

        if stages.contains(StageSet::TYPE_CHECK) {
            let type_checker = TypeChecker::new(&resolutions, &modules, arena, &typed_defs);
            let (type_errors, typed_hir) = type_checker.check_program(program);
            if !type_errors.is_empty() {
                return Err(CompileError::TypeCheck(
                    type_errors
                        .into_iter()
                        .next()
                        .expect(
                            "type_errors.is_empty() was false so there must be at least one error",
                        ),
                ));
            }
            hir = typed_hir;
        }

        // ── Stage 4: Lower HIR to MIR ───────────────────────────────
        let mut mir = MirProgram {
            procs: HashMap::new(),
            proc_names: HashMap::new(),
            startup: None,
        };

        // Only lower MIR if HIR was actually produced (TYPE_CHECK ran).
        if stages.contains(StageSet::LOWER_MIR) && stages.contains(StageSet::TYPE_CHECK) {
            let mut mir_lower = MirLower::new();
            mir = mir_lower.lower(&hir).map_err(CompileError::MirLower)?;
        }

        // ── Stage 5: Optimize MIR ───────────────────────────────────
        if stages.contains(StageSet::OPTIMIZE) {
            let opt_errors = optimize_program(&mut mir);
            if !opt_errors.is_empty() {
                eprintln!("warning: optimization errors:");
                for err in &opt_errors {
                    eprintln!("  optimization warning: {err}");
                }
            }
        }

        // ── Stage 6: Codegen — emit EXRAIL ──────────────────────────
        let exrail = if stages.contains(StageSet::CODEGEN) {
            lower_program(&mir).to_string()
        } else {
            String::new()
        };

        Ok(CompileOutput {
            program,
            modules,
            resolutions,
            typed_defs,
            hir,
            exrail,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stageset_all() {
        let all = StageSet::ALL;
        assert!(all.contains(StageSet::PARSE));
        assert!(all.contains(StageSet::CODEGEN));
    }

    #[test]
    fn test_stageset_check() {
        let check = StageSet::CHECK;
        assert!(check.contains(StageSet::PARSE));
        assert!(check.contains(StageSet::RESOLVE));
        assert!(check.contains(StageSet::TYPE_CHECK));
        assert!(!check.contains(StageSet::LOWER_MIR));
        assert!(!check.contains(StageSet::CODEGEN));
    }

    #[test]
    fn test_stageset_emit_mir() {
        let emit = StageSet::EMIT_MIR;
        assert!(emit.contains(StageSet::LOWER_MIR));
        assert!(!emit.contains(StageSet::OPTIMIZE));
        assert!(!emit.contains(StageSet::CODEGEN));
    }
}

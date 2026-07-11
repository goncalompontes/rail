//! Compiler compilation pipeline — orchestrator that wires all Compiler stages together.
//!
//! The [`Session`] provides a single entry point for compiling a Rail source
//! directory through the entire compiler pipeline: parse + name resolution, type
//! checking, HIR construction, hardware allocation, optimization, and EXRAIL
//! lowering. Intermediate results are exposed in [`CompileOutput`] for debugging
//! and tooling.

use std::fmt;
use std::path::Path;

use bumpalo::Bump;

use crate::shared::diagnostic::Diagnostic;
use crate::codegen::hw::allocator::AllocateResult;
use crate::codegen::hw::config::HardwareConfig;
use crate::codegen::ir::ExrailProgram;
use crate::error::{CompileError, LowerError};
use crate::optimizer::driver::Optimizer;
use crate::semantic::check::builder::HirBuilder;
use crate::semantic::check::typechecker::{TcSnapshot, TypeChecker};
use crate::semantic::env::Env;
use crate::semantic::ir::program::HirProgram;

// ---------------------------------------------------------------------------
// Task 1.1 — CompileOutput
// ---------------------------------------------------------------------------

/// The output of a successful compilation through the compiler pipeline.
///
/// Mirrors the old pipeline's `CompileOutput` philosophy of exposing
/// intermediate results for debugging and tooling.
pub struct CompileOutput<'prog> {
    /// The fully built environment — modules, store, and definitions.
    pub env: Env<'prog>,
    /// Type-checker results: expression-node-to-type and name-to-resolution maps.
    pub tc_snapshot: TcSnapshot,
    /// The optimized HIR program (post-optimization passes).
    pub hir: HirProgram,
    /// Hardware allocation results (VPIN assignments per device).
    pub allocation: AllocateResult,
    /// The final EXRAIL program ready for rendering.
    pub exrail: ExrailProgram,
}

impl fmt::Debug for CompileOutput<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompileOutput")
            .field("tc_snapshot", &self.tc_snapshot)
            .field("hir", &"<HirProgram>")
            .field("allocation", &self.allocation)
            .field("exrail", &self.exrail)
            .finish_non_exhaustive()
    }
}

// ---------------------------------------------------------------------------
// Task 1.2 — PipelineError
// ---------------------------------------------------------------------------

/// Errors that can occur during compiler pipeline compilation.
///
/// Mirrors the old pipeline's `CompileError` per-variant pattern.
#[derive(Debug)]
pub enum PipelineError {
    /// Errors from the parsing and name resolution phase.
    Diagnostics(Vec<Diagnostic>),
    /// Errors from the type-checking phase.
    CompileErrors(Vec<CompileError>),
    /// Errors from the EXRAIL lowering phase.
    LowerErrors(Vec<LowerError>),
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PipelineError::Diagnostics(diags) => {
                write!(f, "resolution/diagnostics errors ({} errors)", diags.len())
            }
            PipelineError::CompileErrors(errs) => {
                write!(f, "type-checking errors ({} errors)", errs.len())
            }
            PipelineError::LowerErrors(errs) => {
                write!(f, "lowering errors ({} errors)", errs.len())
            }
        }
    }
}

impl From<Vec<Diagnostic>> for PipelineError {
    fn from(diags: Vec<Diagnostic>) -> Self {
        PipelineError::Diagnostics(diags)
    }
}

impl From<Vec<CompileError>> for PipelineError {
    fn from(errors: Vec<CompileError>) -> Self {
        PipelineError::CompileErrors(errors)
    }
}

impl From<Vec<LowerError>> for PipelineError {
    fn from(errors: Vec<LowerError>) -> Self {
        PipelineError::LowerErrors(errors)
    }
}

// ---------------------------------------------------------------------------
// Task 1.3 — Session
// ---------------------------------------------------------------------------

/// Compilation session for the compiler pipeline.
///
/// Stateless — created per compilation.
pub struct Session;

impl Session {
    pub fn new() -> Self {
        Session
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Task 1.4 — compile()
// ---------------------------------------------------------------------------

impl Session {
    /// Compile a Rail program from a source directory through the compiler pipeline.
    ///
    /// # Arguments
    /// * `source_dir` — Directory containing `main.rail` and other source files
    /// * `hw_config` — Hardware configuration for pin allocation
    /// * `arena` — Bump allocator for AST
    ///
    /// # Returns
    /// * `Ok(CompileOutput)` — compilation succeeded
    /// * `Err(PipelineError)` — compilation failed at some stage
    #[allow(clippy::needless_pass_by_value)]
    pub fn compile<'prog>(
        &self,
        source_dir: &Path,
        hw_config: &HardwareConfig,
        arena: &'prog Bump,
    ) -> Result<CompileOutput<'prog>, PipelineError> {
        // ── Stage 1: Parse + name resolution ──────────────────────────
        let mut env = Env::build(source_dir, arena).map_err(PipelineError::Diagnostics)?;

        // ── Stage 2: Type checking ────────────────────────────────────
        // TypeChecker borrows `env` by `&mut`. The borrow is scoped so that
        // `env` is available again after type checking completes.
        let (compile_errors, tc_snapshot) = {
            let type_checker = TypeChecker::new(&mut env);
            type_checker.check()
        };
        if !compile_errors.is_empty() {
            return Err(PipelineError::CompileErrors(compile_errors));
        }
        let tc_snapshot = tc_snapshot.expect(
            "TypeChecker returned Ok with no errors — TcSnapshot should always be present"
        );

        // ── Stage 3: HIR construction ─────────────────────────────────
        // HirBuilder takes `&mut env.store` and `&env.modules` simultaneously
        // via field-level borrowing. Scoped so borrows end after build().
        let hir = {
            let builder = HirBuilder::new(
                &mut env.store,
                &env.modules,
                &tc_snapshot.nodes,
                &tc_snapshot.resolved,
                env.root_id,
            );
            builder.build()
        };

        // ── Stage 4: HW board allocation ─────────────────────────────
        // Board-level allocation produces the `AllocationResult` needed
        // by EXRAIL lowering (maps device kinds to board pin ranges).
        // Returns an empty result if no hardware config is needed.
        let board_allocation = crate::codegen::hw::allocator::allocate(hw_config);
        // Allocation per-pin data: populated by the HW allocation pass
        // (passes::allocate) which walks init bodies and replaces device
        // field values with concrete VPINs. The pass is not yet wired —
        // VPIN replacement is deferred. Programs without device definitions
        // compile successfully with the empty result.
        let allocation = AllocateResult {
            boards: board_allocation.boards.clone(),
            pins: Vec::new(),
            errors: Vec::new(),
        };

        // ── Stage 5: Optimization ─────────────────────────────────────
        let hir = {
            let mut optimizer = Optimizer::new(hir);
            optimizer.optimize();
            optimizer.into_program()
        };

        // ── Stage 6: EXRAIL lowering ─────────────────────────────────
        let exrail = hir
            .lower_to_exrail(&board_allocation)
            .map_err(PipelineError::LowerErrors)?;

        Ok(CompileOutput {
            env,
            tc_snapshot,
            hir,
            allocation,
            exrail,
        })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codegen::hw::config::HardwareConfig;

    /// Create a minimal `HardwareConfig` with no boards for testing.
    fn empty_hw_config() -> HardwareConfig {
        HardwareConfig {
            board: vec![],
            instance: vec![],
        }
    }

    #[test]
    fn session_new_and_default() {
        let _session = Session::new();
        let _default_session = Session::default();
        // Both are stateless, just verify they can be created.
        // No assertions needed — the test passes if construction succeeds.
    }

    #[test]
    fn compile_empty_dir_fails_with_diagnostics() {
        // Compiling a non-existent directory should produce Diagnostics errors.
        let session = Session::new();
        let bad_path = Path::new("/nonexistent/rail/project");
        let arena = Bump::new();
        let hw_config = empty_hw_config();

        let result = session.compile(bad_path, &hw_config, &arena);
        assert!(
            result.is_err(),
            "expected Err for nonexistent source directory"
        );
        match result {
            Err(PipelineError::Diagnostics(_)) => {} // expected
            other => panic!("expected Diagnostics error, got: {other:?}"),
        }
    }

    #[test]
    fn pipeline_error_display() {
        let diag_err = PipelineError::Diagnostics(vec![]);
        assert!(diag_err.to_string().contains("diagnostics"));

        let compile_err = PipelineError::CompileErrors(vec![]);
        assert!(compile_err.to_string().contains("type-checking"));

        let lower_err = PipelineError::LowerErrors(vec![]);
        assert!(lower_err.to_string().contains("lowering"));
    }

    #[test]
    fn Compiler_error_from_vecs() {
        let _: PipelineError = Vec::<Diagnostic>::new().into();
        let _: PipelineError = Vec::<CompileError>::new().into();
        let _: PipelineError = Vec::<LowerError>::new().into();
    }

    #[test]
    fn Compiler_output_struct_fields() {
        // Verify CompileOutput can be constructed (type-check only).
        // Full construction requires a successful compile, tested separately.
        let _ = std::mem::size_of::<CompileOutput<'_>>();
    }

    #[test]
    fn Compiler_error_debug_and_display_consistency() {
        // Diagnostic doesn't implement Debug, so use CompileErrors variant.
        let err = PipelineError::CompileErrors(vec![CompileError::new(
            crate::error::CompileErrorKind::TypeMismatch {
                expected: crate::semantic::ir::ty::Ty::Int,
                found: crate::semantic::ir::ty::Ty::Bool,
            },
            (0..0).into(),
        )]);
        let display = format!("{err}");
        assert!(display.contains("type-checking"), "display: {display}");
        // Debug output should be non-empty and mention the error.
        let debug = format!("{err:?}");
        assert!(!debug.is_empty());
    }
}

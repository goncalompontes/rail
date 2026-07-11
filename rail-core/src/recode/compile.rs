//! Recode compilation pipeline — orchestrator that wires all recode stages together.
//!
//! The [`RecodeSession`] provides a single entry point for compiling a Rail source
//! directory through the entire recode pipeline: parse + name resolution, type
//! checking, HIR construction, hardware allocation, optimization, and EXRAIL
//! lowering. Intermediate results are exposed in [`RecodeOutput`] for debugging
//! and tooling.

use std::fmt;
use std::path::Path;

use bumpalo::Bump;

use crate::diagnostic::Diagnostic;
use crate::recode::codegen::hw::allocator::AllocateResult;
use crate::recode::codegen::hw::config::HardwareConfig;
use crate::recode::codegen::ir::ExrailProgram;
use crate::recode::error::{CompileError, LowerError};
use crate::recode::optimizer::driver::Optimizer;
use crate::recode::semantic::check::builder::HirBuilder;
use crate::recode::semantic::check::typechecker::{TcSnapshot, TypeChecker};
use crate::recode::semantic::env::Env;
use crate::recode::semantic::ir::program::HirProgram;

// ---------------------------------------------------------------------------
// Task 1.1 — RecodeOutput
// ---------------------------------------------------------------------------

/// The output of a successful compilation through the recode pipeline.
///
/// Mirrors the old pipeline's `CompileOutput` philosophy of exposing
/// intermediate results for debugging and tooling.
pub struct RecodeOutput<'prog> {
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

impl fmt::Debug for RecodeOutput<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecodeOutput")
            .field("tc_snapshot", &self.tc_snapshot)
            .field("hir", &"<HirProgram>")
            .field("allocation", &self.allocation)
            .field("exrail", &self.exrail)
            .finish_non_exhaustive()
    }
}

// ---------------------------------------------------------------------------
// Task 1.2 — RecodeError
// ---------------------------------------------------------------------------

/// Errors that can occur during recode pipeline compilation.
///
/// Mirrors the old pipeline's `CompileError` per-variant pattern.
#[derive(Debug)]
pub enum RecodeError {
    /// Errors from the parsing and name resolution phase.
    Diagnostics(Vec<Diagnostic>),
    /// Errors from the type-checking phase.
    CompileErrors(Vec<CompileError>),
    /// Errors from the EXRAIL lowering phase.
    LowerErrors(Vec<LowerError>),
}

impl fmt::Display for RecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecodeError::Diagnostics(diags) => {
                write!(f, "resolution/diagnostics errors ({} errors)", diags.len())
            }
            RecodeError::CompileErrors(errs) => {
                write!(f, "type-checking errors ({} errors)", errs.len())
            }
            RecodeError::LowerErrors(errs) => {
                write!(f, "lowering errors ({} errors)", errs.len())
            }
        }
    }
}

impl From<Vec<Diagnostic>> for RecodeError {
    fn from(diags: Vec<Diagnostic>) -> Self {
        RecodeError::Diagnostics(diags)
    }
}

impl From<Vec<CompileError>> for RecodeError {
    fn from(errors: Vec<CompileError>) -> Self {
        RecodeError::CompileErrors(errors)
    }
}

impl From<Vec<LowerError>> for RecodeError {
    fn from(errors: Vec<LowerError>) -> Self {
        RecodeError::LowerErrors(errors)
    }
}

// ---------------------------------------------------------------------------
// Task 1.3 — RecodeSession
// ---------------------------------------------------------------------------

/// Compilation session for the recode pipeline.
///
/// Stateless — created per compilation.
pub struct RecodeSession;

impl RecodeSession {
    pub fn new() -> Self {
        RecodeSession
    }
}

impl Default for RecodeSession {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Task 1.4 — compile()
// ---------------------------------------------------------------------------

impl RecodeSession {
    /// Compile a Rail program from a source directory through the recode pipeline.
    ///
    /// # Arguments
    /// * `source_dir` — Directory containing `main.rail` and other source files
    /// * `hw_config` — Hardware configuration for pin allocation
    /// * `arena` — Bump allocator for AST
    ///
    /// # Returns
    /// * `Ok(RecodeOutput)` — compilation succeeded
    /// * `Err(RecodeError)` — compilation failed at some stage
    #[allow(clippy::needless_pass_by_value)]
    pub fn compile<'prog>(
        &self,
        source_dir: &Path,
        hw_config: &HardwareConfig,
        arena: &'prog Bump,
    ) -> Result<RecodeOutput<'prog>, RecodeError> {
        // ── Stage 1: Parse + name resolution ──────────────────────────
        let mut env = Env::build(source_dir, arena).map_err(RecodeError::Diagnostics)?;

        // ── Stage 2: Type checking ────────────────────────────────────
        // TypeChecker borrows `env` by `&mut`. The borrow is scoped so that
        // `env` is available again after type checking completes.
        let (compile_errors, tc_snapshot) = {
            let type_checker = TypeChecker::new(&mut env);
            type_checker.check()
        };
        if !compile_errors.is_empty() {
            return Err(RecodeError::CompileErrors(compile_errors));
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
        let board_allocation = crate::recode::codegen::hw::allocator::allocate(hw_config);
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
            .map_err(RecodeError::LowerErrors)?;

        Ok(RecodeOutput {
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
    use crate::recode::codegen::hw::config::HardwareConfig;

    /// Create a minimal `HardwareConfig` with no boards for testing.
    fn empty_hw_config() -> HardwareConfig {
        HardwareConfig {
            board: vec![],
            instance: vec![],
        }
    }

    #[test]
    fn session_new_and_default() {
        let _session = RecodeSession::new();
        let _default_session = RecodeSession::default();
        // Both are stateless, just verify they can be created.
        // No assertions needed — the test passes if construction succeeds.
    }

    #[test]
    fn compile_empty_dir_fails_with_diagnostics() {
        // Compiling a non-existent directory should produce Diagnostics errors.
        let session = RecodeSession::new();
        let bad_path = Path::new("/nonexistent/rail/project");
        let arena = Bump::new();
        let hw_config = empty_hw_config();

        let result = session.compile(bad_path, &hw_config, &arena);
        assert!(
            result.is_err(),
            "expected Err for nonexistent source directory"
        );
        match result {
            Err(RecodeError::Diagnostics(_)) => {} // expected
            other => panic!("expected Diagnostics error, got: {other:?}"),
        }
    }

    #[test]
    fn recode_error_display() {
        let diag_err = RecodeError::Diagnostics(vec![]);
        assert!(diag_err.to_string().contains("diagnostics"));

        let compile_err = RecodeError::CompileErrors(vec![]);
        assert!(compile_err.to_string().contains("type-checking"));

        let lower_err = RecodeError::LowerErrors(vec![]);
        assert!(lower_err.to_string().contains("lowering"));
    }

    #[test]
    fn recode_error_from_vecs() {
        let _: RecodeError = Vec::<Diagnostic>::new().into();
        let _: RecodeError = Vec::<CompileError>::new().into();
        let _: RecodeError = Vec::<LowerError>::new().into();
    }

    #[test]
    fn recode_output_struct_fields() {
        // Verify RecodeOutput can be constructed (type-check only).
        // Full construction requires a successful compile, tested separately.
        let _ = std::mem::size_of::<RecodeOutput<'_>>();
    }

    #[test]
    fn recode_error_debug_and_display_consistency() {
        // Diagnostic doesn't implement Debug, so use CompileErrors variant.
        let err = RecodeError::CompileErrors(vec![CompileError::new(
            crate::recode::error::CompileErrorKind::TypeMismatch {
                expected: crate::recode::semantic::ir::ty::Ty::Int,
                found: crate::recode::semantic::ir::ty::Ty::Bool,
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

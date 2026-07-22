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

use crate::codegen::hw::allocator::AllocationResult;
use crate::codegen::hw::config::HardwareConfig;
use crate::codegen::ir::ExrailProgram;
use crate::error::{CompileError, LowerError, LowerErrorKind};
use crate::optimizer::driver::Optimizer;
use crate::semantic::check::builder::HirBuilder;
use crate::semantic::check::typechecker::{TcSnapshot, TypeChecker};
use crate::semantic::env::Env;
use crate::semantic::ir::program::HirProgram;
use crate::shared::diagnostic::Diagnostic;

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
    pub allocation: AllocationResult,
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
        let tc_snapshot = tc_snapshot
            .expect("TypeChecker returned Ok with no errors — TcSnapshot should always be present");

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

        // ── Stage 4: HW board & pin allocation ──────────────────────
        // Walk init bodies to find device MakeComposite nodes and
        // replace UnallocatedPin placeholders with concrete VPINs.
        let mut hir = hir;
        let allocate_result = crate::optimizer::passes::allocate::apply(&mut hir, hw_config);
        let allocation = AllocationResult {
            boards: allocate_result.boards,
            errors: allocate_result.errors,
            next_free_vpin: allocate_result.next_free_vpin,
            pins: allocate_result.pins,
        };

        // Board-level allocation failures (duplicate address, out-of-range,
        // VPIN overflow) have no downstream detector of their own — unlike
        // device-pin failures, which happen to get caught later by
        // codegen::lower's UnallocatedPin check. Gate here so neither
        // failure class can silently produce Ok(...) with a misconfigured
        // hardware setup, and so the precise message survives instead of
        // being replaced by that generic downstream one.
        if !allocation.errors.is_empty() {
            return Err(PipelineError::LowerErrors(
                allocation
                    .errors
                    .iter()
                    .map(|message| {
                        LowerError::new(
                            LowerErrorKind::AllocationFailed {
                                message: message.clone(),
                            },
                            crate::shared::span::dummy_span(0..0),
                        )
                    })
                    .collect(),
            ));
        }

        // ── Stage 5: Optimization ─────────────────────────────────────
        let hir = {
            let mut optimizer = Optimizer::new(hir);
            optimizer.optimize();
            optimizer.into_program()
        };

        // ── Stage 6: EXRAIL lowering ─────────────────────────────────
        let exrail = hir
            .lower_to_exrail(&allocation)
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

    fn test_hw_config() -> HardwareConfig {
        use crate::codegen::hw::config::{
            AddressRange, BoardInstance, BoardType, PinCapabilities, PinKind,
        };
        HardwareConfig {
            board: vec![BoardType {
                name: "GPIO".into(),
                description: None,
                address_range: AddressRange {
                    start: 0x20,
                    end: 0x27,
                },
                pins: PinCapabilities {
                    kind: vec![PinKind::DigitalOut, PinKind::DigitalIn],
                    count: 16,
                },
            }],
            instance: vec![BoardInstance {
                type_name: "GPIO".into(),
                count: 1,
                address: None,
            }],
        }
    }

    /// §4.3 regression: a board-level HW allocation failure (here, asking
    /// for more board instances than the address range can hold) must
    /// fail the whole pipeline instead of returning `Ok(...)` with a
    /// silently-misconfigured hardware setup.
    #[test]
    fn compile_fails_on_board_allocation_error() {
        use crate::codegen::hw::config::{
            AddressRange, BoardInstance, BoardType, PinCapabilities, PinKind,
        };
        let hw = HardwareConfig {
            board: vec![BoardType {
                name: "GPIO".into(),
                description: None,
                // Only one address available (0x20..=0x20)...
                address_range: AddressRange {
                    start: 0x20,
                    end: 0x20,
                },
                pins: PinCapabilities {
                    kind: vec![PinKind::DigitalOut],
                    count: 16,
                },
            }],
            // ...but two instances requested.
            instance: vec![BoardInstance {
                type_name: "GPIO".into(),
                count: 2,
                address: None,
            }],
        };
        let tmp = std::env::temp_dir().join("rail-cf-alloc-gate");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("main.rail"), "pub proc main() {}\n").unwrap();
        let arena = Bump::new();
        match Session::new().compile(&tmp, &hw, &arena) {
            Ok(_) => panic!("expected board allocation failure to abort the pipeline"),
            Err(PipelineError::LowerErrors(errors)) => {
                assert!(!errors.is_empty(), "expected at least one LowerError");
            }
            Err(other) => panic!("expected PipelineError::LowerErrors, got: {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Part 2 regression: a type error inside an *imported* file must
    /// carry that file's identity in its span, not the importing file's —
    /// this is the concrete scenario the file-carrying `Span` type exists
    /// to get right (previously, spans were bare byte offsets with no
    /// file identifier at all, so nothing downstream could distinguish
    /// them in a multi-file project).
    #[test]
    fn compile_error_in_imported_file_carries_that_files_span() {
        let hw = empty_hw_config();
        let tmp = std::env::temp_dir().join("rail-cf-multifile-span");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("sub")).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "import sub\n\nproc f() {\n    sub::helper::broken();\n}\n",
        )
        .unwrap();
        std::fs::write(
            tmp.join("sub/helper.rail"),
            "pub proc broken() {\n    let y = 1 + true;\n}\n",
        )
        .unwrap();
        let arena = Bump::new();
        match Session::new().compile(&tmp, &hw, &arena) {
            Err(PipelineError::CompileErrors(errors)) => {
                assert!(!errors.is_empty(), "expected at least one CompileError");
                let file_name = crate::shared::interner::resolve(errors[0].span.context);
                assert!(
                    file_name.contains("helper.rail"),
                    "expected the error's span to be attributed to helper.rail (where `1 + true` \
                     actually is), got: {file_name:?}"
                );
            }
            other => {
                panic!("expected CompileErrors from the imported file's type error, got: {other:?}")
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn compile_device_method_if_expr() {
        let hw = test_hw_config();
        let tmp = std::env::temp_dir().join("rail-cf-t1");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let t1 = new turnout {}\nlet t2 = new turnout {}\npub proc main() { if t1.is_thrown() { t2.close() } }\n",
        ).unwrap();
        let arena = Bump::new();
        match Session::new().compile(&tmp, &hw, &arena) {
            Ok(out) => assert!(!out.exrail.items.is_empty()),
            Err(e) => panic!("compilation failed: {e:?}"),
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Part 3 end-to-end regression: a full `on <condition> { body }`
    /// source string compiles clean through the entire pipeline (parse,
    /// name resolution, typecheck, HIR, optimize, lower) and the rendered
    /// output contains the real `ONSENSOR(...)` trigger, the body
    /// statement, and `DONE` — not the old always-empty stub.
    #[test]
    fn compile_event_handler_end_to_end() {
        let hw = test_hw_config();
        let tmp = std::env::temp_dir().join("rail-cf-event-handler");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let s = new sensor {}\nlet t = new turnout {}\non s.is_active() { t.throw(); }\n",
        )
        .unwrap();
        let arena = Bump::new();
        let out = match Session::new().compile(&tmp, &hw, &arena) {
            Ok(out) => out,
            Err(e) => panic!("compilation failed: {e:?}"),
        };
        let mut buf = Vec::new();
        out.exrail.write(&mut buf).unwrap();
        let output = String::from_utf8(buf).unwrap();
        assert!(
            output.contains("ONSENSOR("),
            "expected ONSENSOR(...) trigger, got:\n{output}"
        );
        assert!(
            output.contains("THROW("),
            "expected the body's THROW(...) statement, got:\n{output}"
        );
        let on_pos = output.find("ONSENSOR(").unwrap();
        let done_pos = output[on_pos..]
            .find("DONE")
            .map(|p| p + on_pos)
            .expect("expected a DONE after the ONSENSOR trigger");
        assert!(
            on_pos < done_pos,
            "expected ONSENSOR before its DONE, got:\n{output}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn ex1_main_track_route() {
        let hw = test_hw_config();
        let tmp = std::env::temp_dir().join("rail-ex1");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let trn1 = new turnout {}\n\
let trn2 = new turnout {}\n\
let sig1_app = new signal {}\n\
let sig2_go = new signal {}\n\
let sig3_ex = new signal {}\n\
pub proc main() {\n\
    sig3_ex.red();\n\
    if trn1.is_thrown() {\n\
        sig1_app.amber();\n\
        sig1_app.red();\n\
        trn1.close()\n\
    };\n\
    if trn2.is_thrown() {\n\
        sig2_go.amber();\n\
        sig2_go.red();\n\
        trn2.close()\n\
    };\n\
    sig1_app.green();\n\
    sig2_go.green()\n\
}\n",
        )
        .unwrap();
        let arena = Bump::new();
        match Session::new().compile(&tmp, &hw, &arena) {
            Ok(out) => assert!(!out.exrail.items.is_empty(), "expected EXRAIL output"),
            Err(e) => panic!("compilation failed: {e}"),
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn Compiler_error_debug_and_display_consistency() {
        let err = PipelineError::CompileErrors(vec![CompileError::new(
            crate::error::CompileErrorKind::TypeMismatch {
                expected: crate::semantic::ir::ty::Ty::Int,
                found: crate::semantic::ir::ty::Ty::Bool,
            },
            crate::shared::span::dummy_span(0..0),
        )]);
        let display = format!("{err}");
        assert!(display.contains("type-checking"), "display: {display}");
        let debug = format!("{err:?}");
        assert!(!debug.is_empty());
    }

    /// §4.1 regression: a `let`-bound value computed from a proc parameter
    /// (not a literal or device binding) and used only as an intrinsic-call
    /// argument must compile — this exercises DCE's liveness-direction fix,
    /// `IntrinsicCall` operand recursion, specialization substituting the
    /// literal call argument through to the intrinsic call, and dead-proc
    /// removal cleaning up the now-orphaned generic (unspecialized) proc
    /// body that would otherwise still be lowered and fail.
    #[test]
    fn compile_let_bound_intrinsic_arg_from_specialized_param() {
        let hw = test_hw_config();
        let tmp = std::env::temp_dir().join("rail-cf-let-bound-intrinsic-arg");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let loco1 = new loco { addr: 3 }\npub proc drive(spd: Int) {\n    let s = spd + 1;\n    loco1.forward(s);\n}\nstartup {\n    drive(10);\n}\n",
        ).unwrap();
        let arena = Bump::new();
        let out = match Session::new().compile(&tmp, &hw, &arena) {
            Ok(out) => out,
            Err(e) => panic!("compilation failed: {e:?}"),
        };
        let mut buf = Vec::new();
        out.exrail.write(&mut buf).unwrap();
        let rendered = String::from_utf8(buf).unwrap();
        assert!(
            rendered.contains("XFWD(3, 11)"),
            "expected the specialized+folded XFWD(3, 11), got:\n{rendered}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

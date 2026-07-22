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
        HardwareConfig::default()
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
            AddressRange, BoardInstance, BoardType, HalDriver, PinCapabilities, PinKind,
        };
        HardwareConfig {
            board: vec![BoardType {
                name: "GPIO".into(),
                description: None,
                driver: HalDriver::Mcp23017,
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
            vpin_floor: 0,
        }
    }

    /// Like `test_hw_config`, but with a PWM-capable board (mirroring the
    /// `Pca9685Servo` board `loco-cli init` seeds by default) for device
    /// types whose fields need a PWM pin (`servo_turnout`, `servo_signal`).
    fn test_pwm_hw_config() -> HardwareConfig {
        use crate::codegen::hw::config::{
            AddressRange, BoardInstance, BoardType, HalDriver, PinCapabilities, PinKind,
        };
        HardwareConfig {
            board: vec![BoardType {
                name: "PWM".into(),
                description: None,
                driver: HalDriver::Pca9685Servo,
                address_range: AddressRange {
                    start: 0x40,
                    end: 0x47,
                },
                pins: PinCapabilities {
                    kind: vec![PinKind::PWM],
                    count: 16,
                },
            }],
            instance: vec![BoardInstance {
                type_name: "PWM".into(),
                count: 1,
                address: None,
            }],
            vpin_floor: 0,
        }
    }

    /// §4.3 regression: a board-level HW allocation failure (here, asking
    /// for more board instances than the address range can hold) must
    /// fail the whole pipeline instead of returning `Ok(...)` with a
    /// silently-misconfigured hardware setup.
    #[test]
    fn compile_fails_on_board_allocation_error() {
        use crate::codegen::hw::config::{
            AddressRange, BoardInstance, BoardType, HalDriver, PinCapabilities, PinKind,
        };
        let hw = HardwareConfig {
            board: vec![BoardType {
                name: "GPIO".into(),
                description: None,
                driver: HalDriver::Mcp23017,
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
            vpin_floor: 0,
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

    /// Regression: `route`/`automation` declarations are never called from
    /// other Rail code by design (there's no Rail syntax to call one) —
    /// they exist to be selected externally via WiThrottle/JMRI, exactly
    /// like `startup` and event handlers. DCE's `remove_dead_procs` used
    /// to only root `startup` and event handlers, so every `route`/
    /// `automation` in a program was unconditionally treated as dead code
    /// and its body silently vanished from the generated EXRAIL — no
    /// error, no warning, just an empty program. Fixed by also rooting
    /// every `Route`/`Automation`-kind proc unconditionally.
    #[test]
    fn compile_route_survives_dce_even_when_never_called() {
        let hw = test_hw_config();
        let tmp = std::env::temp_dir().join("rail-cf-route-dce");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let t = new turnout {}\nroute main = \"Main Route\" {\n    t.throw();\n}\n",
        )
        .unwrap();
        let arena = Bump::new();
        let out = Session::new().compile(&tmp, &hw, &arena).unwrap();
        let mut buf = Vec::new();
        out.exrail.write(&mut buf).unwrap();
        let rendered = String::from_utf8_lossy(&buf);
        assert!(
            rendered.contains("ROUTE") && rendered.contains("THROW"),
            "route body was dropped by DCE, got:\n{rendered}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Complementary case to `compile_route_survives_dce_even_when_never_called`:
    /// a plain `pub proc` that nothing calls, launches, forks, or sends is
    /// correctly treated as dead code by DCE and produces no sequence at
    /// all — this is intended behavior, not a bug. `pub` only governs
    /// cross-module import visibility; it is not an EXRAIL-level "external
    /// entry point" marker the way `route`/`automation`/`startup`/event
    /// handlers are. Asserted explicitly so this distinction stays
    /// regression-proof and doesn't get miscategorized as a bug again.
    #[test]
    fn compile_uncalled_pub_proc_is_correctly_dropped_by_dce() {
        let hw = test_hw_config();
        let tmp = std::env::temp_dir().join("rail-cf-uncalled-pub-proc-dce");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let t = new turnout {}\npub proc main() {\n    t.throw();\n}\n",
        )
        .unwrap();
        let arena = Bump::new();
        let out = Session::new().compile(&tmp, &hw, &arena).unwrap();
        let mut buf = Vec::new();
        out.exrail.write(&mut buf).unwrap();
        let rendered = String::from_utf8_lossy(&buf);
        assert!(
            !rendered.contains("SEQUENCE") && !rendered.contains("THROW"),
            "expected the uncalled pub proc's body to be dropped by DCE, got:\n{rendered}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Compiles a small program through the full pipeline and asserts the
    /// rendered output contains `expected_macro` — shared helper for the 5
    /// newly-exposed device type tests below.
    fn assert_device_compiles(hw: &HardwareConfig, source: &str, test_name: &str, expected_macro: &str) {
        let tmp = std::env::temp_dir().join(format!("rail-cf-devtype-{test_name}"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("main.rail"), source).unwrap();
        let arena = Bump::new();
        let out = match Session::new().compile(&tmp, hw, &arena) {
            Ok(out) => out,
            Err(e) => panic!("compilation failed for {test_name}: {e:?}"),
        };
        let mut buf = Vec::new();
        out.exrail.write(&mut buf).unwrap();
        let rendered = String::from_utf8_lossy(&buf);
        assert!(
            rendered.contains(expected_macro),
            "expected {test_name} output to contain {expected_macro:?}, got:\n{rendered}"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn compile_servo_turnout_emits_servo_turnout_macro() {
        assert_device_compiles(
            &test_pwm_hw_config(),
            "let t = new servo_turnout { active: 100, inactive: 40, profile: \"medium\" }\nroute r = \"r\" {\n    t.throw();\n}\n",
            "servo-turnout",
            "SERVO_TURNOUT(",
        );
    }

    #[test]
    fn compile_dcc_turnout_emits_dcc_address_turnout_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "let t = new dcc_turnout { addr: 25, subaddr: 0 }\nroute r = \"r\" {\n    t.throw();\n}\n",
            "dcc-turnout",
            "TURNOUT(1, 25, 0)",
        );
    }

    #[test]
    fn compile_virtual_turnout_emits_turnout_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "let t = new virtual_turnout {}\nroute r = \"r\" {\n    t.throw();\n}\n",
            "virtual-turnout",
            "TURNOUT(",
        );
    }

    #[test]
    fn compile_dcc_signal_emits_dcc_signal_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "let s = new dcc_signal { addr: 25, subaddr: 0 }\nroute r = \"r\" {\n    s.red();\n}\n",
            "dcc-signal",
            "DCC_SIGNAL(",
        );
    }

    #[test]
    fn compile_servo_signal_emits_servo_signal_macro() {
        assert_device_compiles(
            &test_pwm_hw_config(),
            "let s = new servo_signal { red: 100, amber: 90, green: 80 }\nroute r = \"r\" {\n    s.red();\n}\n",
            "servo-signal",
            "SERVO_SIGNAL(",
        );
    }

    #[test]
    fn compile_sensor_latch_unlatch_emit_latch_macros() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new sensor {}\nroute r = \"r\" {\n    s.latch();\n    s.unlatch();\n}\n",
            "sensor-latch",
            "LATCH(",
        );
    }

    #[test]
    fn compile_sensor_wait_gte_emits_atgte_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new sensor {}\nroute r = \"r\" {\n    s.wait_gte(500);\n}\n",
            "sensor-wait-gte",
            "ATGTE(",
        );
    }

    #[test]
    fn compile_sensor_wait_lt_emits_atlt_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new sensor {}\nroute r = \"r\" {\n    s.wait_lt(500);\n}\n",
            "sensor-wait-lt",
            "ATLT(",
        );
    }

    #[test]
    fn compile_sensor_wait_timeout_emits_attimeout_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new sensor {}\nroute r = \"r\" {\n    s.wait_timeout(1000);\n}\n",
            "sensor-wait-timeout",
            "ATTIMEOUT(",
        );
    }

    #[test]
    fn compile_signal_wait_red_emits_wait_while_red_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new signal {}\nroute r = \"r\" {\n    s.wait_red();\n}\n",
            "signal-wait-red",
            "WAIT_WHILE_RED(",
        );
    }

    #[test]
    fn compile_signal_blink_emits_blink_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new signal {}\nroute r = \"r\" {\n    s.blink_red(500, 500);\n}\n",
            "signal-blink",
            "BLINK(",
        );
    }

    #[test]
    fn compile_signal_fade_emits_fade_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let s = new signal {}\nroute r = \"r\" {\n    s.fade_green(128, 1000);\n}\n",
            "signal-fade",
            "FADE(",
        );
    }

    #[test]
    fn compile_pin_set_reset_emit_set_reset_macros() {
        assert_device_compiles(
            &test_hw_config(),
            "let p = new pin {}\nroute r = \"r\" {\n    p.set();\n    p.reset();\n}\n",
            "pin-set-reset",
            "SET(",
        );
    }

    #[test]
    fn compile_pin_latch_unlatch_emit_latch_macros() {
        assert_device_compiles(
            &test_hw_config(),
            "let p = new pin {}\nroute r = \"r\" {\n    p.latch();\n    p.unlatch();\n}\n",
            "pin-latch-unlatch",
            "LATCH(",
        );
    }

    /// Regression: `LATCH`/`UNLATCH` address a real, fixed-size 256-entry
    /// firmware array directly by VPIN (`RMFT2::flags[256]` in
    /// `EXRAIL2.h`/`.cpp`) — not a separate id namespace, the *same* VPIN
    /// space every other device uses, just capped at <256 for this one
    /// feature. A device allocated a VPIN at or above 256 (routine once a
    /// `vpin_floor`/enough devices push allocation that high) must be a
    /// compile error, not silently-wrong EXRAIL real firmware rejects.
    #[test]
    fn compile_pin_latch_with_vpin_at_or_above_256_is_a_compile_error() {
        let mut hw = test_hw_config();
        hw.vpin_floor = 300;
        let tmp = std::env::temp_dir().join("rail-cf-latch-out-of-range");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let p = new pin {}\nroute r = \"r\" {\n    p.latch();\n}\n",
        )
        .unwrap();
        let arena = Bump::new();
        match Session::new().compile(&tmp, &hw, &arena) {
            Err(PipelineError::LowerErrors(errors)) => {
                assert!(!errors.is_empty(), "expected at least one LowerError");
            }
            other => panic!("expected LowerErrors for an out-of-range LATCH vpin, got: {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn compile_pin_blink_fade_emit_blink_fade_macros() {
        assert_device_compiles(
            &test_hw_config(),
            "let p = new pin {}\nroute r = \"r\" {\n    p.blink(500, 500);\n    p.fade(128, 1000);\n}\n",
            "pin-blink-fade",
            "BLINK(",
        );
    }

    #[test]
    fn compile_pin_servo_emits_servo_macro() {
        assert_device_compiles(
            &test_hw_config(),
            "let p = new pin {}\nroute r = \"r\" {\n    p.servo(90, \"medium\", 500);\n}\n",
            "pin-servo",
            "SERVO(",
        );
    }

    /// Regression: `delay(ms)` used to be a completely dead language
    /// feature — `prelude.rail` had a vestigial `pub proc delay(ms: Int) { }`
    /// stub with an empty body and no wiring to `TimingCommand::Delay`
    /// (that stdlib source file, and the `#[intrinsic(...)]` attribute
    /// mechanism its own doc comment described, don't get injected into
    /// compilation anywhere — dead code from before the device-method
    /// rewrite). `delay`/`delay_mins`/`delay_random` are now real builtin
    /// free (non-device) functions lowering to real `DELAY`/`DELAYMINS`/
    /// `DELAYRANDOM` EXRAIL commands.
    #[test]
    fn compile_delay_emits_delay_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    delay(1000);\n}\n",
            "delay",
            "DELAY(1000)",
        );
    }

    #[test]
    fn compile_delay_mins_emits_delaymins_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    delay_mins(5);\n}\n",
            "delay-mins",
            "DELAYMINS(5)",
        );
    }

    #[test]
    fn compile_delay_random_emits_delayrandom_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    delay_random(1000, 2000);\n}\n",
            "delay-random",
            "DELAYRANDOM(1000, 2000)",
        );
    }

    #[test]
    fn compile_poweron_poweroff_emit_track_power_macros() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    poweron();\n    poweroff();\n}\n",
            "poweron-poweroff",
            "POWERON",
        );
    }

    #[test]
    fn compile_join_unjoin_read_loco_emit_dcc_macros() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    join();\n    unjoin();\n    read_loco();\n}\n",
            "join-unjoin-read-loco",
            "JOIN",
        );
    }

    #[test]
    fn compile_print_serial_emit_output_macros() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    print(\"hello\");\n    serial(\"world\");\n}\n",
            "print-serial",
            "PRINT(\"hello\")",
        );
    }

    #[test]
    fn compile_set_loco_emits_setloco_macro() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    set_loco(42);\n}\n",
            "set-loco",
            "SETLOCO(42)",
        );
    }

    /// Regression: the implicit/ambient `loco` binding every proc/route/
    /// automation/startup/event-handler body has in scope (`inject_loco`
    /// in `semantic/check/resolve.rs`) used to be typed `Ty::Unit` — so
    /// `loco.forward(80)` etc. couldn't even resolve a method, let alone
    /// lower correctly. Fixed to `Ty::Device(implicit_loco)`, and the
    /// `LocoForward`/`LocoReverse`/`LocoFunctionOn`/`LocoFunctionOff`
    /// lowering arms now check for the ambient device kind and emit real
    /// bare `FWD`/`REV`/`FON`/`FOFF` (not the explicit-cab `XFWD`/etc a
    /// real declared `new loco {}` device still gets — see
    /// `compile_explicit_loco_device_still_emits_remote_commands` below).
    #[test]
    fn compile_ambient_loco_forward_reverse_function_emit_bare_macros() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    loco.forward(80);\n    loco.reverse(60);\n    loco.function_on(3);\n    loco.function_off(3);\n}\n",
            "ambient-loco-basic",
            "FWD(80)",
        );
    }

    /// Regression: `loco.stop()`/`loco.set_speed()` on the ambient binding
    /// used to be *unconditionally* a compile error (the explicit-cab
    /// safety concern doesn't apply here — this is the task acting on its
    /// own current loco, exactly the safe, intended real EXRAIL idiom).
    #[test]
    fn compile_ambient_loco_stop_and_set_speed_emit_bare_macros() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "route r = \"r\" {\n    loco.set_speed(50);\n    loco.stop();\n}\n",
            "ambient-loco-stop-set-speed",
            "STOP",
        );
    }

    /// Negative regression: a real, explicitly declared `loco` device must
    /// keep emitting the explicit-cab `XFWD`/etc — the ambient/explicit
    /// discrimination in `is_ambient_loco` must not accidentally treat a
    /// declared device as the ambient binding.
    #[test]
    fn compile_explicit_loco_device_still_emits_remote_commands() {
        assert_device_compiles(
            &HardwareConfig::default(),
            "let l = new loco { addr: 5 }\nroute r = \"r\" {\n    l.forward(80);\n}\n",
            "explicit-loco-device",
            "XFWD(5, 80)",
        );
    }

    /// Negative regression: `stop()`/`set_speed()` on a real, explicitly
    /// declared `loco` device must still be a compile error — only the
    /// ambient binding is safe for these.
    #[test]
    fn compile_explicit_loco_device_stop_is_still_a_compile_error() {
        let tmp = std::env::temp_dir().join("rail-cf-explicit-loco-stop-error");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("main.rail"),
            "let l = new loco { addr: 5 }\nroute r = \"r\" {\n    l.stop();\n}\n",
        )
        .unwrap();
        let arena = Bump::new();
        match Session::new().compile(&tmp, &HardwareConfig::default(), &arena) {
            Err(PipelineError::LowerErrors(errors)) => {
                assert!(!errors.is_empty(), "expected at least one LowerError");
            }
            other => panic!("expected LowerErrors for l.stop() on an explicit loco device, got: {other:?}"),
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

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

use crate::codegen::exrail::ExrailProgram;
use crate::codegen::lower::ExrailLower;
use crate::codegen::verify::ExrailVerify;
use crate::optimizer::mir::MirLower;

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
/// * `exrail` — the generated EXRAIL program (if codegen succeeded).
#[derive(Debug)]
pub struct CompileOutput<'bump, 'tcx> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,
    pub typed_defs: HashMap<NodeId, DefKind>,
    pub hir: HirProgram<'tcx>,
    pub exrail: Option<ExrailProgram>,
}

/// a compilation error — typed per-phase.
///
/// Each variant carries a `Vec` of all errors from that phase, so clients
/// can report every diagnostic to the user in a single pass.
#[derive(Debug)]
pub enum CompileError<'bump> {
    Resolution(Vec<ResolutionError>),
    TypeCheck(Vec<TypeError<'bump>>),
    Codegen(Vec<String>),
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
            CompileError::Codegen(errors) => {
                for e in errors {
                    writeln!(f, "Codegen error: {e}")?;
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
    /// any phase (parsing, resolution) produces errors.
    ///
    /// # Errors
    /// Returns `CompileError` if parsing or resolution fails.
    pub fn compile<'bump>(
        &mut self,
        source_dir: &Path,
        arena: &'bump Bump,
    ) -> Result<CompileOutput<'bump, 'bump>, CompileError<'bump>> {
        let main_path = source_dir.join("main.rail");

        // reuse the same parse_file helper that the resolver uses for imports.
        let program = resolution::parse_file(&main_path, arena)
            .map_err(|e| CompileError::Resolution(vec![e]))?;

        let mut resolver = Resolver::new();
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, source_dir, arena);

        if !errors.is_empty() {
            return Err(CompileError::Resolution(errors));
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
            return Err(CompileError::TypeCheck(type_errors));
        }

        // MIR lowering + EXRAIL codegen in a scoped block so that `mir`
        // (which borrows `hir`) is dropped before `hir` is moved into
        // CompileOutput.
        let exrail = {
            // MIR lowering — convert HIR to CFG-based MIR.
            let mut lower = MirLower::new(&hir);
            let mut mir = lower
                .lower()
                .map_err(|e| CompileError::Codegen(vec![format!("MIR lowering: {e}")]))?;

            // MIR optimization — constant folding, propagation, etc.
            let opt_errors = mir.optimize();
            if !opt_errors.is_empty() {
                let errors: Vec<String> = opt_errors.iter().map(ToString::to_string).collect();
                return Err(CompileError::Codegen(errors));
            }

            // EXRAIL codegen — lower optimized MIR to EXRAIL IR.
            let exrail_lower = ExrailLower::new();
            let exrail_program = exrail_lower
                .lower(&mir)
                .map_err(|e| CompileError::Codegen(vec![format!("EXRAIL codegen: {e}")]))?;

            // EXRAIL verification — validate the generated EXRAIL program.
            let verify = ExrailVerify::new();
            let verify_errors = verify.verify(&exrail_program);
            if !verify_errors.is_empty() {
                let errors: Vec<String> = verify_errors.iter().map(ToString::to_string).collect();
                return Err(CompileError::Codegen(errors));
            }

            Some(exrail_program)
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
    use std::sync::atomic::{AtomicU32, Ordering};

    use bumpalo::Bump;

    use super::super::resolution::ResolutionErrorKind;
    use super::super::type_check::TypeErrorKind;
    use super::{CompileError, CompileOutput, Session};

    static TEST_DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

    /// Helper: write source to a temp directory, compile, and return the result.
    fn compile_source(source: &str) -> Result<CompileOutput<'static, 'static>, CompileError<'static>> {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("rail_test_session_{}_{}", std::process::id(), id));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rail"), source).unwrap();
        let mut session = Session::new();
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let result = session.compile(&dir, arena);
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    #[test]
    fn test_session_compile_empty() {
        let result = compile_source("startup { }");
        assert!(result.is_ok(), "compile failed: {:?}", result.err());
        let output = result.unwrap();
        // startup { } produces one startup item with an empty block
        assert_eq!(output.hir.startup_items.len(), 1);
    }

    #[test]
    fn test_session_compile_proc() {
        let result = compile_source("proc foo() { } startup { foo(); }");
        assert!(result.is_ok(), "compile failed: {:?}", result.err());
    }

    #[test]
    fn test_session_compile_composite_init() {
        let result = compile_source(
            r"
        composite Point { x: Int y: Int }
        let p = new Point(1, 2)
        startup { }
        ",
        );
        assert!(result.is_ok(), "compile failed: {:?}", result.err());
    }

    #[test]
    fn test_session_compile_unresolved_name() {
        let result = compile_source("proc foo() { bar(); }");
        assert!(result.is_err(), "expected compile error");
        match result.err().unwrap() {
            CompileError::Resolution(errors) => {
                assert!(!errors.is_empty(), "expected at least one resolution error");
                assert!(matches!(errors[0].kind, ResolutionErrorKind::UnresolvedName(_)));
            }
            _ => panic!("expected Resolution error, got something else"),
        }
    }

    #[test]
    fn test_session_compile_type_error() {
        let result = compile_source("proc foo() -> Int { true; }");
        assert!(result.is_err(), "expected compile error");
        match result.err().unwrap() {
            CompileError::TypeCheck(errors) => {
                assert!(!errors.is_empty(), "expected at least one type error");
                assert!(matches!(errors[0].kind, TypeErrorKind::ReturnTypeMismatch { .. }));
            }
            _ => panic!("expected TypeCheck error, got something else"),
        }
    }

    #[test]
    fn test_session_compile_binding_expr() {
        let result = compile_source(
            r"
        let x = const 42
        startup { }
        ",
        );
        assert!(result.is_ok(), "compile failed: {:?}", result.err());
    }

    #[test]
    fn test_session_compile_proc_with_params() {
        let result = compile_source(
            r"
        proc add(a: Int, b: Int) -> Int { a + b; }
        startup { add(1, 2); }
        ",
        );
        assert!(result.is_ok(), "compile failed: {:?}", result.err());
    }

    #[test]
    fn test_session_compile_empty_program() {
        let result = compile_source("startup { }");
        assert!(result.is_ok(), "compile failed: {:?}", result.err());
        let output = result.unwrap();
        assert!(
            !output.hir.startup_items.is_empty(),
            "expected at least one startup item"
        );
    }

    #[test]
    fn test_session_parse_error() {
        let result = compile_source("totally invalid syntax @@@");
        assert!(
            result.is_err(),
            "expected compile error for invalid syntax"
        );
        match result.err().unwrap() {
            CompileError::Resolution(errors) => {
                assert!(!errors.is_empty(), "expected at least one resolution error");
                // Parse errors come wrapped as ResolutionErrorKind::ParseError
                assert!(
                    errors.iter().any(|e| matches!(e.kind, ResolutionErrorKind::ParseError(..))),
                    "expected at least one ParseError, got: {errors:?}"
                );
            }
            other => {
                panic!("expected Resolution error wrapping ParseError, got: {other:?}");
            }
        }
    }

    #[test]
    fn test_session_multiple_errors() {
        // Multiple unresolved names should all be reported
        let result = compile_source(
            "proc foo() { undefined1(); undefined2(); }",
        );
        match result.err().unwrap() {
            CompileError::Resolution(errors) => {
                assert!(
                    errors.len() >= 2,
                    "expected at least 2 resolution errors, got {}",
                    errors.len()
                );
            }
            _ => panic!("expected Resolution error"),
        }
    }
}

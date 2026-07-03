//! Shared test helpers for Rail integration tests.
//!
//! Provides common utilities used across all test modules.

// Functions in this module are used by some integration test binaries but not
// all, which triggers dead_code warnings when compiled independently.
#![allow(dead_code)]

use std::sync::atomic::{AtomicU32, Ordering};

use bumpalo::Bump;
use rail_core::lexer::lex;
use rail_core::parser::{self, ParseState};
use rail_core::semantic::resolution::{ModuleData, Resolver};
use rail_core::semantic::type_check::TypeChecker;
use rail_core::semantic::hir::HirProgram;
use rail_core::semantic::session::{CompileError, CompileOutput, Session};
use rail_core::optimizer::mir::{MirLower, MirProgram};
use chumsky::Parser;
use std::collections::{HashMap, HashSet};
use std::path::Path;

static TEST_DIR_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Write source to a temp directory, compile via Session, and return the result.
/// This mirrors the compile_source helper in session.rs but is available
/// to all integration tests.
pub fn compile_source(
    source: &str,
) -> Result<CompileOutput<'static, 'static>, CompileError<'static>> {
    let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("rail_test_helpers_{}_{}", std::process::id(), id));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.rail"), source).unwrap();
    let mut session = Session::new();
    let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
    let result = session.compile(&dir, arena);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Parse, resolve, type-check, and lower to MIR.
/// This is the standard pipeline for tests.
pub fn source_to_mir(source: &str) -> MirProgram<'static> {
    let arena = Bump::new();
    let tokens: Vec<_> = lex(source).map(|(t, _)| t).collect();
    let mut state = ParseState::new(&arena);
    let program = parser::program::program_parser()
        .parse_with_state(tokens.as_slice(), &mut state)
        .into_result()
        .expect("parse failed");

    let mut resolver = Resolver::new();
    let (resolutions, mut modules, errors, typed_defs) =
        resolver.resolve(program, Path::new("."), &arena);
    assert!(errors.is_empty(), "resolution errors: {errors:?}");

    modules.insert(
        Path::new(".").to_path_buf(),
        ModuleData { program, exports: HashSet::new(), export_defs: HashMap::new() },
    );

    let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
    let checker = TypeChecker::new(&resolutions, &modules, ty_arena, &typed_defs);
    let (errors, hir) = checker.check_program(program);
    assert!(errors.is_empty(), "type errors: {errors:?}");

    let hir: &'static HirProgram<'static> = Box::leak(Box::new(hir));
    let mut lower = MirLower::new(hir);
    lower.lower().expect("MIR lowering failed")
}

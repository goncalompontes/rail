//! Crash regression tests.
//!
//! These tests verify that specific inputs that previously crashed
//! the compiler now produce clean errors instead.
//!
//! Each test documents the input, what it previously did (crash/panic),
//! and what it should do now (graceful error).

mod helpers;

/// Previously: parser panic on empty program
/// Now: empty startup block compiles successfully
#[test]
fn crash_empty_program() {
    // An empty program with just a startup block should not crash
    let mir = helpers::source_to_mir("startup { }");
    assert!(mir.startup.is_some(), "startup should be present");
}

/// Previously: type checker panic on unused binding
/// Now: unused binding compiles cleanly
#[test]
fn crash_unused_binding() {
    // A binding that's never used should not crash the type checker
    let mir = helpers::source_to_mir(r#"
        proc main() -> Int { let x = 42; x; }
        startup { main(); }
    "#);
    let main_id = mir.proc_names.iter()
        .find_map(|(id, n)| {
            if rail_core::interner::resolve(*n) == "main" { Some(*id) } else { None }
        })
        .expect("main proc should exist");
    assert!(mir.procs.contains_key(&main_id), "main should have a CFG");
}

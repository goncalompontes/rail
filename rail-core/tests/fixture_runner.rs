//! Multi-mode fixture test runner.
//!
//! Discovers `.rail` files in `tests/fixtures/` and runs each through
//! configurable pipeline stages (Check, Mir, Opt). Output is compared
//! via insta snapshots, one per mode per fixture.

mod helpers;

use std::ffi::OsStr;
use std::fs;
use std::path::Path;

/// Which compilation stages to run and snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestMode {
    /// Parse -> Resolve -> TypeCheck only (no MIR).
    Check,
    /// Full pipeline through MIR lowering.
    Mir,
    /// Full pipeline through MIR optimization.
    Opt,
}

impl TestMode {
    fn suffix(&self) -> &'static str {
        match self {
            TestMode::Check => "check",
            TestMode::Mir => "mir",
            TestMode::Opt => "opt",
        }
    }
}

/// Run a single fixture file in the given mode and return the output string.
fn run_fixture(path: &Path, mode: TestMode) -> String {
    let source = fs::read_to_string(path).expect("failed to read fixture");

    match mode {
        TestMode::Check => {
            let mir = helpers::source_to_mir(&source);
            let proc_count = mir.procs.len();
            let has_startup = mir.startup.is_some();
            format!("OK: {proc_count} procedures, startup={has_startup}")
        }
        TestMode::Mir => {
            let mir = helpers::source_to_mir(&source);
            format!("{mir}")
        }
        TestMode::Opt => {
            let mut mir = helpers::source_to_mir(&source);
            let errors = mir.optimize();
            let opt_errors: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
            format!(
                "--- optimization errors ---\n{}\n\n--- optimized MIR ---\n{}",
                if opt_errors.is_empty() {
                    "none".to_string()
                } else {
                    opt_errors.join("\n")
                },
                mir
            )
        }
    }
}

/// Run all fixtures through all modes and snapshot results.
///
/// Snapshots are named: `<fixture_name>__<mode>`.
/// Failures are collected and reported together rather than aborting on the first.
#[test]
fn fixture_check_mir_opt_all() {
    let fixtures_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures");

    let mut total = 0;
    let mut passed = 0;
    let mut failed = Vec::new();

    if !fixtures_dir.exists() {
        return; // No fixtures yet
    }

    for entry in fs::read_dir(&fixtures_dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension() == Some(OsStr::new("rail")) {
            let name = path.file_stem().unwrap().to_string_lossy().to_string();

            for mode in &[TestMode::Check, TestMode::Mir, TestMode::Opt] {
                total += 1;
                let snapshot_name = format!("{name}__{}", mode.suffix());
                let output = run_fixture(&path, *mode);

                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    insta::assert_snapshot!(snapshot_name, output);
                }));

                match result {
                    Ok(()) => passed += 1,
                    Err(e) => {
                        failed.push(format!("{name} ({:?})", mode));
                        let msg = if let Some(s) = e.downcast_ref::<&str>() {
                            s.to_string()
                        } else if let Some(s) = e.downcast_ref::<String>() {
                            s.clone()
                        } else {
                            "unknown error (see snapshot output)".to_string()
                        };
                        eprintln!("FAILED: {name} ({mode:?}): {msg}");
                    }
                }
            }
        }
    }

    if !failed.is_empty() {
        panic!(
            "{} / {total} fixture tests failed:\n  {}",
            failed.len(),
            failed.join("\n  ")
        );
    }

    eprintln!("fixtures: {passed}/{passed} passed");
}

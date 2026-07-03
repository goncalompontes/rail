//! CLI integration tests for the railc binary.
//!
//! Tests that the binary handles common invocations correctly.

use std::process::Command;

/// Path to the railc binary, set by cargo at build time.
const RAILC_BIN: &str = env!("CARGO_BIN_EXE_railc");

/// `railc --help` should print usage information and exit successfully.
#[test]
fn test_cli_help() {
    let output = Command::new(RAILC_BIN)
        .arg("--help")
        .output()
        .expect("failed to run railc");
    assert!(output.status.success(), "railc --help should succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("railc") || stdout.contains("Usage"),
        "help output should contain usage info, got: {stdout}"
    );
}

/// `railc` with no arguments should fail and print usage.
#[test]
fn test_cli_no_args() {
    let output = Command::new(RAILC_BIN)
        .output()
        .expect("failed to run railc");
    assert!(!output.status.success(), "railc with no args should fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Usage") || stderr.contains("railc"),
        "stderr should mention usage, got: {stderr}"
    );
}

/// `railc` on a non-existent file should fail gracefully.
#[test]
fn test_cli_missing_file() {
    let output = Command::new(RAILC_BIN)
        .arg("/nonexistent/file.rail")
        .output()
        .expect("failed to run railc");
    assert!(!output.status.success(), "railc should fail on missing file");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("error") || stderr.contains("Error"),
        "stderr should mention error, got: {stderr}"
    );
}

/// `railc` with an invalid source file should fail with diagnostics.
#[test]
fn test_cli_invalid_source() {
    let dir = std::env::temp_dir().join(format!("railc_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("main.rail"), "totally invalid syntax @@@").unwrap();
    let source_path = dir.join("main.rail");

    let output = Command::new(RAILC_BIN)
        .arg(&source_path)
        .output()
        .expect("failed to run railc");
    assert!(!output.status.success(), "railc should fail on invalid source");

    let _ = std::fs::remove_dir_all(&dir);
}

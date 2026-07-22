use std::process::Command;

/// Create a minimal valid Rail project in a temp directory and return it.
fn project_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("failed to create temp dir");

    // Create src/main.rail with a valid startup block
    std::fs::create_dir(dir.path().join("src")).expect("failed to create src dir");
    std::fs::write(
        dir.path().join("src").join("main.rail"),
        "startup {\n    // Your automation code here\n}\n",
    )
    .expect("failed to write main.rail");

    // Create hardware.toml (empty is valid — uses empty configuration)
    std::fs::write(dir.path().join("hardware.toml"), "")
        .expect("failed to write hardware.toml");

    dir
}

#[test]
fn test_check_success() {
    let dir = project_dir();

    let output = Command::new(env!("CARGO_BIN_EXE_loco-cli"))
        .args(["check", "--manifest-path", dir.path().to_str().unwrap()])
        .output()
        .expect("failed to run loco-cli check");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "check should succeed\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("Check succeeded"),
        "check should print 'Check succeeded'\nstdout:\n{stdout}"
    );
}

#[test]
fn test_build_success() {
    let dir = project_dir();
    let out_dir = dir.path().join("out");
    std::fs::create_dir(&out_dir).expect("failed to create out dir");

    let output = Command::new(env!("CARGO_BIN_EXE_loco-cli"))
        .args([
            "build",
            "--manifest-path",
            dir.path().to_str().unwrap(),
            "--output-dir",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run loco-cli build");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "build should succeed\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("Build successful"),
        "build should print 'Build successful'\nstdout:\n{stdout}"
    );

    // Check output files were created
    let h_path = out_dir.join("myAutomation.h");
    let wiring_path = out_dir.join("wiring_report.txt");
    assert!(h_path.exists(), "myAutomation.h should be created");
    assert!(wiring_path.exists(), "wiring_report.txt should be created");

    // Verify wiring report has expected header
    let report = std::fs::read_to_string(&wiring_path)
        .expect("failed to read wiring_report.txt");
    assert!(
        report.contains("=== Wiring Report ==="),
        "wiring report should have header"
    );
}

#[test]
fn test_build_no_main_rail() {
    let dir = tempfile::tempdir().expect("failed to create temp dir");

    let output = Command::new(env!("CARGO_BIN_EXE_loco-cli"))
        .args(["build", "--manifest-path", dir.path().to_str().unwrap()])
        .output()
        .expect("failed to run loco-cli build");

    assert!(
        !output.status.success(),
        "build should fail without main.rail"
    );
}

#[test]
fn test_check_no_main_rail() {
    let dir = tempfile::tempdir().expect("failed to create temp dir");

    let output = Command::new(env!("CARGO_BIN_EXE_loco-cli"))
        .args(["check", "--manifest-path", dir.path().to_str().unwrap()])
        .output()
        .expect("failed to run loco-cli check");

    assert!(
        !output.status.success(),
        "check should fail without main.rail"
    );
}

#[test]
fn test_build_no_hardware_config() {
    let dir = tempfile::tempdir().expect("failed to create temp dir");

    // Create src/main.rail but no hardware.toml
    std::fs::create_dir(dir.path().join("src")).expect("failed to create src dir");
    std::fs::write(
        dir.path().join("src").join("main.rail"),
        "startup {\n    // Your automation code here\n}\n",
    )
    .expect("failed to write main.rail");

    let out_dir = dir.path().join("out");
    std::fs::create_dir(&out_dir).expect("failed to create out dir");

    let output = Command::new(env!("CARGO_BIN_EXE_loco-cli"))
        .args([
            "build",
            "--manifest-path",
            dir.path().to_str().unwrap(),
            "--output-dir",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("failed to run loco-cli build");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "build should succeed without hardware.toml\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        out_dir.join("myAutomation.h").exists(),
        "myAutomation.h should be created"
    );
}

// Note: `config board add`/`config instance add` are interactive
// (dialoguer::Input/Select), and dialoguer refuses to run at all when
// stdin isn't an actual TTY ("IO error: not a terminal") — piped-stdin
// subprocess testing isn't viable without a pty-emulation dependency this
// crate doesn't have. §6.1/§6.2's fixes are unit-tested directly instead,
// against the pure Result-returning helpers in
// loco-cli/src/commands/config.rs (`parse_count`, `push_into_array_of_tables`).

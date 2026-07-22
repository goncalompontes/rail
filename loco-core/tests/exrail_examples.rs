//! Real-world EXRAIL example corpus — end-to-end compilation test.
//!
//! `loco-core/tests/fixtures/real_exrail/*.h` holds real `myAutomation.h`
//! files fetched from DCC-EX's own documentation and public GitHub layouts
//! (kept verbatim for provenance — Rail doesn't parse EXRAIL, these are
//! reference material, not compiled directly). `fixtures/converted/*.rail`
//! holds hand-written Rail source that captures the *expressible* subset of
//! each real example's structure (turnouts, signals, sensors, sequences/
//! routes/automations, delays, event handlers) — real-world EXRAIL leans
//! heavily on constructs Rail doesn't support yet (ambient/implicit loco
//! control, RESERVE/FREE, FOLLOW, POWERON/POWEROFF, PRINT, SET_TRACK,
//! turntables, several HAL device types), so these are representative
//! translations of the expressible core, not full 1:1 ports — see each
//! file's header comment for what was left out and why.
//!
//! This file lives directly at `tests/exrail_examples.rs` (not nested under
//! a subdirectory) specifically so Cargo's test auto-discovery picks it up
//! — a previous `tests/e2e/` suite was nested and never actually ran under
//! `cargo test --workspace`, undetected for a long time (see
//! `share/docs/GAP_REGISTER.md`).

use std::fs;
use std::path::Path;

use bumpalo::Bump;
use loco_core::codegen::hw::config::{
    AddressRange, BoardInstance, BoardType, HalDriver, HardwareConfig, PinCapabilities, PinKind,
};
use loco_core::compile::Session;

/// A generous hardware config covering every board kind the converted
/// fixtures need: digital I/O (turnouts/signals/sensors/generic pins) and
/// PWM (servo turnouts/signals).
fn fixture_hw_config() -> HardwareConfig {
    HardwareConfig {
        board: vec![
            BoardType {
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
            },
            BoardType {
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
            },
        ],
        instance: vec![
            BoardInstance {
                type_name: "GPIO".into(),
                count: 4,
                address: None,
            },
            BoardInstance {
                type_name: "PWM".into(),
                count: 2,
                address: None,
            },
        ],
        vpin_floor: 100,
    }
}

/// Compiles every `.rail` fixture under `tests/fixtures/converted/` and
/// asserts each one succeeds and produces non-trivial EXRAIL output.
/// Run with `cargo test --test exrail_examples -- --nocapture` to see
/// which fixture is being compiled if one fails.
#[test]
fn all_converted_real_world_examples_compile() {
    let fixtures_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/converted");
    let hw = fixture_hw_config();

    let mut entries: Vec<_> = fs::read_dir(&fixtures_dir)
        .unwrap_or_else(|e| panic!("failed to read {fixtures_dir:?}: {e}"))
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "rail"))
        .collect();
    entries.sort_by_key(std::fs::DirEntry::path);

    assert!(
        !entries.is_empty(),
        "expected at least one .rail fixture under {fixtures_dir:?}"
    );

    let mut failures = Vec::new();
    for entry in &entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();

        let tmp = std::env::temp_dir().join(format!("rail-exrail-examples-{name}"));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        fs::copy(entry.path(), tmp.join("main.rail")).unwrap();

        let arena = Bump::new();
        match Session::new().compile(&tmp, &hw, &arena) {
            Ok(out) => {
                let mut buf = Vec::new();
                out.exrail.write(&mut buf).unwrap();
                if buf.is_empty() {
                    failures.push(format!("{name}: compiled but produced empty output"));
                }
            }
            Err(e) => failures.push(format!("{name}: {e:?}")),
        }
        let _ = fs::remove_dir_all(&tmp);
    }

    assert!(
        failures.is_empty(),
        "{} of {} converted real-world fixtures failed to compile:\n{}",
        failures.len(),
        entries.len(),
        failures.join("\n")
    );
}

/// Sanity check that the raw reference fixtures (real EXRAIL, not Rail)
/// are actually present — guards against this whole corpus silently
/// evaporating (e.g. an accidental `tests/fixtures` rename) with no test
/// ever noticing, the same failure mode that let `tests/e2e/` rot.
#[test]
fn real_exrail_reference_corpus_is_present() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/real_exrail");
    let count = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("failed to read {dir:?}: {e}"))
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "h"))
        .count();
    assert!(
        count >= 15,
        "expected at least 15 real EXRAIL reference files under {dir:?}, found {count}"
    );
}

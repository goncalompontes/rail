use std::fs;
use std::path::Path;
use std::process;

use bumpalo::Bump;

use rail_core::recode::compile::{RecodeError, RecodeSession};
use rail_core::recode::codegen::hw::config::HardwareConfig;

pub fn run(project_dir: &str, output_dir: &str) {
    let project_dir = Path::new(project_dir);
    let output_dir = Path::new(output_dir);

    // ── Discover project files ──────────────────────────────
    let main_rail_path = project_dir.join("src").join("main.rail");
    if !main_rail_path.exists() {
        eprintln!(
            "Error: no main.rail found at {}",
            main_rail_path.display()
        );
        process::exit(1);
    }

    // ── Load hardware config (optional) ─────────────────────
    let hw_config_path = project_dir.join("hardware.toml");
    let hw_config = if hw_config_path.exists() {
        let toml_str = fs::read_to_string(&hw_config_path).unwrap_or_else(|e| {
            eprintln!("Error reading {}: {e}", hw_config_path.display());
            process::exit(1);
        });
        match HardwareConfig::parse(&toml_str) {
            Ok(cfg) => cfg,
            Err(errors) => {
                for err in &errors {
                    eprintln!("Error in hardware.toml: {err}");
                }
                process::exit(1);
            }
        }
    } else {
        HardwareConfig {
            board: vec![],
            instance: vec![],
        }
    };

    // ── Compile ─────────────────────────────────────────────
    let arena = Bump::new();
    let session = RecodeSession::new();

    let output = match session.compile(project_dir, &hw_config, &arena) {
        Ok(out) => out,
        Err(err) => {
            match err {
                RecodeError::Diagnostics(diags) => {
                    for d in &diags {
                        eprintln!("error: {}", d.message);
                        for note in &d.notes {
                            eprintln!("  note: {note}");
                        }
                    }
                }
                RecodeError::CompileErrors(errs) => {
                    for e in &errs {
                        eprintln!("type error: {e}");
                        for note in &e.notes {
                            eprintln!("  note: {note}");
                        }
                    }
                }
                RecodeError::LowerErrors(errs) => {
                    for e in &errs {
                        eprintln!("lowering error: {}", e.kind);
                        for note in &e.notes {
                            eprintln!("  note: {note}");
                        }
                    }
                }
            }
            process::exit(1);
        }
    };

    // ── Create output directory ─────────────────────────────
    fs::create_dir_all(output_dir).unwrap_or_else(|e| {
        eprintln!("Error creating output directory: {e}");
        process::exit(1);
    });

    // ── Write myAutomation.h ────────────────────────────────
    let h_path = output_dir.join("myAutomation.h");
    output.exrail.write_to_file(&h_path).unwrap_or_else(|e| {
        eprintln!("Error writing {}: {e}", h_path.display());
        process::exit(1);
    });

    // ── Write wiring report ─────────────────────────────────
    let wiring_path = output_dir.join("wiring_report.txt");
    let proc_count = output.hir.proc_bodies.keys().count();

    let mut report = String::new();
    report.push_str("=== Wiring Report ===\n\n");
    report.push_str(&format!("Procedures compiled: {proc_count}\n"));
    report.push_str(&format!(
        "Device allocations: {}\n\n",
        output.allocation.pins.len()
    ));

    if output.allocation.pins.is_empty() {
        report.push_str("No device allocations.\n");
    } else {
        report.push_str(&format!(
            "{:<8} {:<12} {:<8} {:<20}\n",
            "VPIN", "Board", "Pin", "Device"
        ));
        report.push_str(&format!(
            "{:-<8} {:-<12} {:-<8} {:-<20}\n",
            "", "", "", ""
        ));
        for pin in &output.allocation.pins {
            let board_name = output
                .allocation
                .boards
                .get(pin.board_index)
                .map(|b| b.type_name.as_str())
                .unwrap_or("?");
            report.push_str(&format!(
                "{:<8} {:<12} {:<8} {:?}\n",
                pin.vpin, board_name, pin.pin, pin.device
            ));
        }
    }

    fs::write(&wiring_path, &report).unwrap_or_else(|e| {
        eprintln!("Error writing {}: {e}", wiring_path.display());
        process::exit(1);
    });

    // ── Print summary ───────────────────────────────────────
    println!("Build successful");
    println!("   Procedures: {proc_count}");
    println!("   Device allocations: {}", output.allocation.pins.len());
    println!("   Output: {}", h_path.display());
    println!("   Wiring report: {}", wiring_path.display());
}

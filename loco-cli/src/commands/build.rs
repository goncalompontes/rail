use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use bumpalo::Bump;

use loco_core::codegen::hw::config::HardwareConfig;
use loco_core::compile::{PipelineError, Session};
use loco_core::diagnostics::{SourceCache, render_diagnostics};

/// Stats from a successful `compile_to_dir` call, used both by `build`'s own
/// summary printout and by other commands (e.g. `install`) that need the
/// compiled output written out without repeating the pipeline wiring.
pub struct CompileToDirResult {
    pub proc_count: usize,
    pub device_allocations: usize,
    pub header_path: PathBuf,
    pub wiring_report_path: PathBuf,
}

/// Finds `src/main.rail` under `project_dir`, loads `hardware.toml` if
/// present, runs the full compile pipeline, and writes `myAutomation.h` plus
/// a wiring report into `output_dir`. Exits the process with a diagnostic on
/// any failure — shared by `build::run` and `install::run` so the pipeline
/// wiring isn't duplicated between them.
pub fn compile_to_dir(project_dir: &Path, output_dir: &Path) -> CompileToDirResult {
    // ── Discover project files ──────────────────────────────
    let main_rail_path = project_dir.join("src").join("main.rail");
    if !main_rail_path.exists() {
        eprintln!("Error: no main.rail found at {}", main_rail_path.display());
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
        HardwareConfig::default()
    };

    // ── Compile ─────────────────────────────────────────────
    let arena = Bump::new();
    let session = Session::new();

    let output = match session.compile(project_dir, &hw_config, &arena) {
        Ok(out) => out,
        Err(err) => {
            let mut cache = SourceCache::from_dir(project_dir);
            let stderr = std::io::stderr();
            let diags: Vec<_> = match err {
                PipelineError::Diagnostics(diags) => diags,
                PipelineError::CompileErrors(errs) => errs.into_iter().map(Into::into).collect(),
                PipelineError::LowerErrors(errs) => errs.into_iter().map(Into::into).collect(),
            };
            render_diagnostics(&diags, &mut cache, &mut stderr.lock())
                .unwrap_or_else(|e| eprintln!("error: failed to render diagnostics: {e}"));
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
        report.push_str(&format!("{:-<8} {:-<12} {:-<8} {:-<20}\n", "", "", "", ""));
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

    CompileToDirResult {
        proc_count,
        device_allocations: output.allocation.pins.len(),
        header_path: h_path,
        wiring_report_path: wiring_path,
    }
}

pub fn run(project_dir: &str, output_dir: &str) {
    let project_dir = Path::new(project_dir);
    let output_dir = Path::new(output_dir);

    let result = compile_to_dir(project_dir, output_dir);

    // ── Print summary ───────────────────────────────────────
    println!("Build successful");
    println!("   Procedures: {}", result.proc_count);
    println!("   Device allocations: {}", result.device_allocations);
    println!("   Output: {}", result.header_path.display());
    println!("   Wiring report: {}", result.wiring_report_path.display());
}

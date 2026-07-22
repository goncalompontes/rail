use std::fs;
use std::path::Path;
use std::process;

use bumpalo::Bump;

use loco_core::compile::{PipelineError, Session};
use loco_core::codegen::hw::config::HardwareConfig;
use loco_core::diagnostics::{render_diagnostics, SourceCache};

pub fn run(project_dir: &str) {
    let project_dir = Path::new(project_dir);

    // Discover project files
    let main_rail_path = project_dir.join("src").join("main.rail");
    if !main_rail_path.exists() {
        eprintln!("Error: no main.rail found at {}", main_rail_path.display());
        process::exit(1);
    }

    let hw_config_path = project_dir.join("hardware.toml");

    // Load hardware config
    let hw_config = if hw_config_path.exists() {
        let toml_str = fs::read_to_string(&hw_config_path)
            .unwrap_or_else(|e| {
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
        eprintln!("Warning: no hardware.toml found — using empty configuration");
        HardwareConfig {
            board: vec![],
            instance: vec![],
        }
    };

    // Compile
    let arena = Bump::new();
    let session = Session::new();

    match session.compile(project_dir, &hw_config, &arena) {
        Ok(output) => {
            let proc_count = output.hir.proc_bodies.keys().count();
            let dev_count = output.allocation.pins.len();
            println!("Check succeeded — no errors found");
            println!("   Procedures: {proc_count}");
            println!("   Device allocations: {dev_count}");
        }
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
    }
}

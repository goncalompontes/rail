//! Rail compiler CLI — command-line interface for the Rail DSL compiler (recode pipeline).
//!
//! Usage: `railc <source-file>`

use std::path::PathBuf;

use bumpalo::Bump;

use rail_core::codegen::hw::config::HardwareConfig;
use rail_core::compile::{RecodeError, RecodeSession};

mod render;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: railc <source-file>");
        std::process::exit(1);
    }

    let path = PathBuf::from(&args[1]);

    // Determine the source directory
    let source_dir = path
        .parent()
        .map(|p| {
            if p.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                p.to_path_buf()
            }
        })
        .unwrap_or_else(|| PathBuf::from("."));

    // Load hardware config if it exists
    let hw_config_path = source_dir.join("hardware.toml");
    let hw_config = if hw_config_path.exists() {
        let toml_str = std::fs::read_to_string(&hw_config_path)
            .unwrap_or_else(|e| { eprintln!("Error reading hardware.toml: {e}"); std::process::exit(1); });
        match HardwareConfig::parse(&toml_str) {
            Ok(cfg) => cfg,
            Err(errors) => {
                for err in &errors { eprintln!("Error in hardware.toml: {err}"); }
                std::process::exit(1);
            }
        }
    } else {
        HardwareConfig { board: vec![], instance: vec![] }
    };

    let arena = Bump::new();
    let session = RecodeSession::new();

    match session.compile(&source_dir, &hw_config, &arena) {
        Ok(output) => {
            let proc_count = output.hir.proc_bodies.keys().count();
            let dev_count = output.allocation.pins.len();
            println!(
                "Compilation successful: {proc_count} procedures, {dev_count} device allocations"
            );
        }
        Err(err) => {
            let source = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Error reading source file '{}': {e}", path.display());
                    std::process::exit(1);
                }
            };
            let diagnostics = recode_error_to_diagnostics(&err);
            render::render_diagnostics(&source, &diagnostics);
            std::process::exit(1);
        }
    }
}

/// Convert a [`RecodeError`] into a list of [`Diagnostic`] values.
fn recode_error_to_diagnostics(err: &RecodeError) -> Vec<rail_core::shared::diagnostic::Diagnostic> {
    match err {
        RecodeError::Diagnostics(diags) => diags.clone(),
        RecodeError::CompileErrors(errs) => {
            errs.iter().map(|e| rail_core::shared::diagnostic::Diagnostic::from(e.clone())).collect()
        }
        RecodeError::LowerErrors(errs) => {
            errs.iter().map(|e| rail_core::shared::diagnostic::Diagnostic::from(e.clone())).collect()
        }
    }
}

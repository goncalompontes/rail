//! Rail compiler CLI — command-line interface for the Rail DSL compiler.
//!
//! Usage: `railc <source-file>`
//!
//! Compiles a Rail source file and displays any errors using
//! ariadne's rich diagnostic output.

use std::path::PathBuf;

use rail_core::diagnostic::Diagnostic;
use rail_core::semantic::session::{CompileError, Session};

mod render;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: railc <source-file>");
        std::process::exit(1);
    }

    let path = PathBuf::from(&args[1]);

    // Determine the source directory (parent of the file, or "." for bare filenames).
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

    let arena = bumpalo::Bump::new();
    let mut session = Session::new();

    match session.compile(&source_dir, &arena) {
        Ok(output) => {
            // Successful compilation — shows pipeline results.
            println!(
                "Compilation successful: {} procedures, {} resolutions, {} MIR blocks, {} EXRAIL sequences",
                output.hir.proc_table.iter().count(),
                output.resolutions.len(),
                output.mir.procs.len(),
                output.exrail.sequences.len(),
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

            let diagnostics = compile_error_to_diagnostics(&err);
            render::render_diagnostics(&source, &diagnostics);
            std::process::exit(1);
        }
    }
}

/// Convert a [`CompileError`] into a list of [`Diagnostic`] values.
fn compile_error_to_diagnostics(err: &CompileError<'_>) -> Vec<Diagnostic> {
    match err {
        CompileError::Resolution(errors) => {
            errors.iter().map(|e| Diagnostic::from(e.clone())).collect()
        }
        CompileError::TypeCheck(errors) => {
            errors.iter().map(|e| Diagnostic::from(e.clone())).collect()
        }
        CompileError::Lower(errors) => {
            errors.iter().map(|e| Diagnostic::from(e.clone())).collect()
        }
    }
}

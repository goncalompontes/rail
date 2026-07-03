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

    if args.len() >= 2 && (args[1] == "--help" || args[1] == "-h") {
        println!("Usage: railc <source-file>");
        println!();
        println!("Compiles a Rail DSL source file and generates EXRAIL output.");
        std::process::exit(0);
    }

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
            // Successful compilation — print stats.
            println!(
                "Compilation successful: {} procedures, {} resolutions",
                output.hir.proc_table.iter().count(),
                output.resolutions.len(),
            );

            // Emit EXRAIL output if codegen succeeded.
            if let Some(ref exrail) = output.exrail {
                match rail_core::codegen::emit::emit(exrail) {
                    Ok(text) => {
                        println!("\n--- EXRAIL Output ---");
                        println!("{text}");
                    }
                    Err(e) => {
                        eprintln!("EXRAIL emission error: {e}");
                    }
                }
            }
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
        CompileError::Codegen(errors) => errors
            .iter()
            .map(|e| Diagnostic {
                message: format!("Codegen error: {e}"),
                span: 0..0,
                notes: Vec::new(),
            })
            .collect(),
    }
}

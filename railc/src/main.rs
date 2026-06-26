use std::path::{Path, PathBuf};
use std::process;

use bumpalo::Bump;
use clap::{Parser, Subcommand, ValueEnum};
use rail_core::compilation::{CompilationUnit, StageSet};

#[derive(Parser)]
#[command(name = "railc", about = "Rail DSL compiler", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Compile a Rail source file to EXRAIL.
    Build {
        /// Path to the .rail file.
        file: PathBuf,
        /// What artifacts to emit (repeatable).
        #[arg(long, default_values = ["exrail"])]
        emit: Vec<Emit>,
    },
    /// Type-check a Rail source file (no codegen).
    Check {
        /// Path to the .rail file.
        file: PathBuf,
    },
}

#[derive(Clone, ValueEnum)]
enum Emit {
    Exrail,
    Mir,
    Hir,
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Build { file, emit } => {
            if let Err(err) = run_build(&file, &emit) {
                eprintln!("error: {err}");
                process::exit(1);
            }
        }
        Command::Check { file } => {
            if let Err(err) = run_check(&file) {
                eprintln!("error: {err}");
                process::exit(1);
            }
        }
    }
}

fn run_build(file: &Path, emit: &[Emit]) -> Result<(), String> {
    let arena = Bump::new();

    // Determine stages from emit flags.
    let emit_exrail = emit.iter().any(|e| matches!(e, Emit::Exrail));
    let emit_mir = emit.iter().any(|e| matches!(e, Emit::Mir));
    let emit_hir = emit.iter().any(|e| matches!(e, Emit::Hir));

    let mut stages = StageSet::ALL;

    // If only specific emits are requested, adjust stages.
    if !emit_exrail {
        stages.remove(StageSet::CODEGEN);
    }
    if !emit_mir && !emit_exrail {
        stages.remove(StageSet::OPTIMIZE);
        stages.remove(StageSet::LOWER_MIR);
    }

    let source_dir = file.parent().unwrap_or(std::path::Path::new("."));
    let mut unit = CompilationUnit::new(source_dir);
    let output = unit.run(stages, &arena).map_err(|e| e.to_string())?;

    // Output requested artifacts.
    if emit_exrail {
        println!("{}", output.exrail);
    }
    if emit_mir {
        // TODO: implement MIR debug output
        println!("(MIR output not yet implemented)");
    }
    if emit_hir {
        // TODO: implement HIR debug output
        println!("(HIR output not yet implemented)");
    }

    Ok(())
}

fn run_check(file: &Path) -> Result<(), String> {
    let arena = Bump::new();
    let source_dir = file.parent().unwrap_or(std::path::Path::new("."));
    let mut unit = CompilationUnit::new(source_dir);
    let _output = unit.run(StageSet::CHECK, &arena).map_err(|e| e.to_string())?;
    println!("type-check passed");
    Ok(())
}

//! Semantic environment — module tree, name binding, and type declaration.
//!
//! The [`Env`] struct holds the entire module tree after it has been parsed,
//! declared, and defined. It is built by a multi-pass pipeline:
//!
//! 1. **Walk** — discover and parse all `.rail` files in the source directory
//! 2. **Register builtins** — inject standard device types (turnout, signal, etc.)
//! 3. **Declare** — register names (types, procs) in each module's namespace
//! 4. **Resolve imports** — wire import declarations to target modules
//! 5. **Define** — resolve type annotations and store full definitions
//! 6. **Resolve** — cross-module name binding resolution
//!
//! ## Sub-modules
//!
//! - [`builtins`] — the `DEVICE_TYPES` table and `register_builtins()`
//! - [`declare`] — the two-pass declare/define logic
//! - [`imports`] — import path resolution

pub mod builtins;
pub mod declare;
pub mod imports;

use std::{
    collections::{HashMap, HashSet},
    fmt,
    fs::{self, File},
    io::Read,
    ops::Range,
    path::Path,
};

use bumpalo::Bump;
use chumsky::{Parser, span::SimpleSpan};
use lasso::Spur;

use crate::{
    core::id_vec::IdVec,
    parser::{self, ParseState},
    parser::ast::{self, Program},
    parser::lexer,
    semantic::check::module_tree::{FileModule, FolderModule, ModuleId, ModuleKind},
    semantic::check::namespace::Namespace,
    semantic::check::resolve::Resolve,
    semantic::check::store::DefStore,
    shared::diagnostic::Diagnostic,
    shared::interner,
};

pub type Diagnostics = Vec<Diagnostic>;

pub struct Env<'prog> {
    pub modules: IdVec<ModuleKind<'prog>>,
    pub root_id: ModuleId<'prog>,
    pub store: DefStore,
    pub arena: &'prog Bump,
}

impl<'prog> Env<'prog> {
    #[allow(clippy::missing_errors_doc)]
    pub fn build(source_dir: &Path, arena: &'prog Bump) -> Result<Self, Diagnostics> {
        let mut modules = IdVec::new();
        let store = DefStore::new();
        let mut diags = Diagnostics::new();
        let mut fs_errors: Vec<String> = Vec::new();

        // ── Pass 0: Walk directory and parse ─────────────
        let root_id = Self::walk_dir(
            arena,
            &mut modules,
            source_dir,
            Path::new("."),
            &mut fs_errors,
        );

        for err in &fs_errors {
            emit(&mut diags, 0..0, err);
        }

        let Some(root_id) = root_id else {
            emit(&mut diags, 0..0, "no .rail files found in source directory");
            return Err(diags);
        };

        let mut env = Env {
            modules,
            root_id,
            store,
            arena,
        };

        // ── Register built-in device types ───────────────
        env.register_builtins();

        // ── Pass 1: Declare ──────────────────────────────
        env.declare(&mut diags);

        // ── Pass 2a: Resolve imports ─────────────────────
        env.resolve_imports(&mut diags);

        // ── Pass 2b: Define ──────────────────────────────
        env.define(&mut diags);

        // ── Pass 3: Resolve name bindings ────────────────
        Resolve::resolve(&mut env.modules, &mut env.store, env.root_id, &mut diags);

        if !diags.is_empty() {
            return Err(diags);
        }

        Ok(env)
    }

    // ── Pass 0: Directory traversal ──────────────────────

    fn walk_dir(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        dir: &Path,
        rel: &Path,
        errors: &mut Vec<String>,
    ) -> Option<ModuleId<'prog>> {
        let entries = Self::read_dir_entries(dir, errors)?;

        let mut curr: Option<FolderModule> = None;

        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(e) => {
                    errors.push(format!("failed to read entry: {e}"));
                    continue;
                }
            };
            let path = entry.path();
            let rel = rel.join(entry.file_name());

            if path.is_file() && path.extension().is_some_and(|e| e == "rail") {
                Self::process_file(arena, modules, &path, &rel, errors, &mut curr);
            } else if path.is_dir() {
                Self::process_subdir(arena, modules, &path, &rel, &entry, errors, &mut curr);
            }
        }

        curr.map(|folder| modules.insert(ModuleKind::Folder(folder)))
    }

    fn read_dir_entries(dir: &Path, errors: &mut Vec<String>) -> Option<fs::ReadDir> {
        match fs::read_dir(dir) {
            Ok(e) => Some(e),
            Err(e) => {
                errors.push(format!("failed to read directory {}: {}", dir.display(), e));
                None
            }
        }
    }

    fn process_file(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        path: &Path,
        rel: &Path,
        errors: &mut Vec<String>,
        curr: &mut Option<FolderModule<'prog>>,
    ) {
        let parent = curr.get_or_insert_default();
        Self::insert_file_module(arena, modules, parent, path, rel, errors);
    }

    fn process_subdir(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        path: &Path,
        rel: &Path,
        entry: &fs::DirEntry,
        errors: &mut Vec<String>,
        curr: &mut Option<FolderModule<'prog>>,
    ) {
        let Some(sub) = Self::walk_dir(arena, modules, path, rel, errors) else {
            return;
        };
        let parent = curr.get_or_insert_default();
        let stem = interner::intern(&entry.file_name().to_string_lossy());
        parent.children.insert(stem, sub);
    }

    // ── File creation ────────────────────────────────────

    fn insert_file_module(
        arena: &'prog Bump,
        modules: &mut IdVec<ModuleKind<'prog>>,
        parent: &mut FolderModule<'prog>,
        path: &Path,
        rel: &Path,
        errors: &mut Vec<String>,
    ) {
        let Some(stem) = Self::file_stem(path) else {
            errors.push(format!("file {} has no stem", path.display()));
            return;
        };

        let source = match Self::read_source(path) {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("failed to read {}: {}", path.display(), e));
                return;
            }
        };

        let Some(prog) = Self::parse_source(arena, &source, errors) else {
            return;
        };

        let id = modules.insert(ModuleKind::File(FileModule {
            program: prog,
            namespace: Namespace::with_builtins(),
            rel_path: rel.to_path_buf(),
            binds: HashMap::new(),
            proc_refs: HashMap::new(),
            startup_proc: None,
            duplicate_items: HashSet::new(),
        }));
        parent.children.insert(stem, id);
    }

    fn file_stem(path: &Path) -> Option<Spur> {
        path.file_stem()
            .map(|s| interner::intern(&s.to_string_lossy()))
    }

    fn read_source(path: &Path) -> Result<String, std::io::Error> {
        let mut content = String::new();
        File::open(path).and_then(|mut f| f.read_to_string(&mut content))?;
        Ok(content)
    }

    fn parse_source(
        arena: &'prog Bump,
        source: &str,
        errors: &mut Vec<String>,
    ) -> Option<&'prog Program<'prog>> {
        let stream = lexer::token_stream(source);
        let mut state = ParseState::new(arena);

        match parser::combinator::program::program_parser()
            .parse_with_state(stream, &mut state)
            .into_result()
        {
            Ok(p) => Some(p),
            Err(errs) => {
                for err in &errs {
                    errors.push(err.to_string());
                }
                None
            }
        }
    }
}

// ── Diagnostic helpers ───────────────────────────────────

pub fn emit(diags: &mut Diagnostics, span: Range<usize>, message: impl Into<String>) {
    diags.push(Diagnostic {
        span,
        message: message.into(),
        notes: vec![],
    });
}

pub fn emit_span(diags: &mut Diagnostics, span: SimpleSpan, message: impl Into<String>) {
    emit(diags, span.start..span.end, message);
}

impl fmt::Display for ast::PathIdent<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, seg) in self.segments.iter().enumerate() {
            if i > 0 {
                f.write_str("::")?;
            }
            write!(f, "{}", interner::resolve(seg.name))?;
        }
        Ok(())
    }
}

//! Ariadne-based rendering for [`Diagnostic`]s — span-accurate, source-
//! snippet terminal output, replacing the old plain `eprintln!` byte-offset
//! dumps.
//!
//! [`SourceCache`] holds each file's raw source text, keyed by the same
//! interned `Spur` every [`Span`](crate::shared::span::Span) carries as its
//! file identity — so a diagnostic's span alone is enough to find and
//! render the right snippet, even across a multi-file project.

use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::path::Path;

use lasso::Spur;

use crate::shared::diagnostic::Diagnostic;
use crate::shared::interner;
use crate::shared::span::AriadneSpan;

/// Maps each file's interned `rel_path` to its raw source text, for
/// rendering ariadne snippets. Build with [`SourceCache::from_dir`].
#[derive(Debug, Default)]
pub struct SourceCache {
    sources: HashMap<Spur, ariadne::Source<String>>,
}

impl SourceCache {
    #[must_use]
    pub fn new() -> Self {
        Self { sources: HashMap::new() }
    }

    /// Registers a file's source text under its interned `rel_path`.
    pub fn insert(&mut self, file: Spur, source: String) {
        self.sources.insert(file, ariadne::Source::from(source));
    }

    /// Walks `project_dir` for every `.rail` file and reads its source
    /// text, interning each file's path (relative to `project_dir`) the
    /// same way `Env::build` does — so the resulting cache's keys match
    /// the file identities already baked into any `Span` produced by a
    /// real compile of this project. A standalone filesystem walk (not
    /// reusing `Env`'s module tree) because compile errors from any
    /// pipeline stage don't carry the `Env` back out on failure — this
    /// works regardless of which stage failed, or whether it succeeded.
    #[must_use]
    pub fn from_dir(project_dir: &Path) -> Self {
        let mut cache = Self::new();
        Self::walk(project_dir, Path::new("."), &mut cache);
        cache
    }

    fn walk(dir: &Path, rel: &Path, cache: &mut Self) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = rel.join(entry.file_name());
            if path.is_file() && path.extension().is_some_and(|e| e == "rail") {
                if let Ok(source) = std::fs::read_to_string(&path) {
                    let file = interner::intern(rel.to_string_lossy());
                    cache.insert(file, source);
                }
            } else if path.is_dir() {
                Self::walk(&path, &rel, cache);
            }
        }
    }
}

impl ariadne::Cache<Spur> for SourceCache {
    type Storage = String;

    fn fetch(&mut self, id: &Spur) -> Result<&ariadne::Source<String>, impl fmt::Debug> {
        self.sources.get(id).ok_or_else(|| format!("no cached source for {id:?}"))
    }

    fn display<'a>(&self, id: &'a Spur) -> Option<impl fmt::Display + 'a> {
        Some(interner::resolve(*id).to_string())
    }
}

/// Renders every diagnostic in `diags` as an ariadne report (source
/// snippet, underline, message, notes) into `w`. A diagnostic with no span
/// (e.g. a `hardware.toml`-derived allocation failure, which has no
/// `.rail` source position at all) falls back to a plain message line.
///
/// # Errors
///
/// Returns an error if writing to `w` fails, or if ariadne itself fails to
/// render a report (e.g. a span pointing at a file missing from `cache`).
pub fn render_diagnostics(diags: &[Diagnostic], cache: &mut SourceCache, w: &mut impl Write) -> std::io::Result<()> {
    for d in diags {
        if let Some(span) = d.span {
            let aspan = AriadneSpan(span);
            let mut builder = ariadne::Report::build(ariadne::ReportKind::Error, aspan);
            builder.set_message(&d.message);
            builder.add_label(ariadne::Label::new(aspan).with_message(&d.message));
            for note in &d.notes {
                builder.add_note(note);
            }
            let report = builder.finish();
            let mut buf = Vec::new();
            report
                .write(&mut *cache, &mut buf)
                .map_err(|e| std::io::Error::other(format!("{e:?}")))?;
            w.write_all(&buf)?;
        } else {
            writeln!(w, "error: {}", d.message)?;
            for note in &d.notes {
                writeln!(w, "  note: {note}")?;
            }
        }
    }
    Ok(())
}

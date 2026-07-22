//! Module tree — FileModule and FolderModule for organizing source files.
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use lasso::Spur;

use crate::parser::ast::Program;
use crate::parser::NodeId;
use crate::semantic::check::namespace::Namespace;
use crate::core::id::Id;
use crate::semantic::ir::ty::{BindDef, ProcDef};

#[derive(Debug)]
pub enum ModuleKind<'prog> {
    File(FileModule<'prog>),
    Folder(FolderModule<'prog>),
}

#[derive(Debug)]
pub struct FileModule<'prog> {
    pub program: &'prog Program<'prog>,
    pub namespace: Namespace<'prog>,
    pub rel_path: PathBuf,
    /// `rel_path` interned — the file identity carried by every span
    /// produced while parsing this file (see `shared::span::Span`).
    pub file: Spur,
    /// The file's raw source text, retained so diagnostics can render a
    /// source snippet without re-reading disk (and without a TOCTOU gap
    /// against files edited after the compile started).
    pub source: String,
    pub binds: HashMap<NodeId, Id<BindDef>>,
    pub proc_refs: HashMap<NodeId, Id<ProcDef>>,
    pub startup_proc: Option<Id<ProcDef>>,
    /// Event handler declarations' allocated proc ids, keyed by the
    /// `EventHandlerDecl`'s `NodeId`. A dedicated field rather than reusing
    /// `proc_refs` — `Resolve::resolve` rebuilds `proc_refs` from scratch
    /// (it tracks proc-name references resolved *within* expressions, a
    /// different concern from declaration-time proc allocation), so
    /// anything stored there by `declare()` would be silently wiped out
    /// once name resolution runs. Unlike `startup_proc`, this is a map
    /// rather than a single `Option` since multiple event handlers per
    /// file are expected and legal.
    pub event_handlers: HashMap<NodeId, Id<ProcDef>>,
    /// Positional indices (into `program.items`) of top-level items that
    /// `declare()` found to be duplicates of an earlier item. `define()`
    /// skips these — without this, a duplicate name still resolves (to the
    /// first declaration's `Id`) and gets defined a second time, corrupting
    /// or crashing `DefStore`. Positional rather than `NodeId`-keyed because
    /// `ProgramItem::Startup`'s payload has no `NodeId`.
    pub duplicate_items: HashSet<usize>,
}

#[derive(Debug, Default)]
pub struct FolderModule<'prog> {
    pub children: HashMap<Spur, Id<ModuleKind<'prog>>>,
}

pub type ModuleId<'prog> = Id<ModuleKind<'prog>>;

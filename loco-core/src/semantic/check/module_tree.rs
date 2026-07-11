//! Module tree — FileModule and FolderModule for organizing source files.
use std::collections::HashMap;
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
    pub binds: HashMap<NodeId, Id<BindDef>>,
    pub proc_refs: HashMap<NodeId, Id<ProcDef>>,
    pub startup_proc: Option<Id<ProcDef>>,
}

#[derive(Debug, Default)]
pub struct FolderModule<'prog> {
    pub children: HashMap<Spur, Id<ModuleKind<'prog>>>,
}

pub type ModuleId<'prog> = Id<ModuleKind<'prog>>;

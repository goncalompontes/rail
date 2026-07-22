//! Import resolution — resolve import paths to module IDs.
//!
//! Pass 2a resolves each `import foo::bar::*` / `import foo::{A, B}` declaration
//! to a target `ModuleId` by walking the folder tree, then writes resolved imports
//! into each module's namespace.

use crate::shared::span::Span as SimpleSpan;
use lasso::Spur;

use crate::{
    parser::ast::{self, ImportDecl, ProgramItem},
    semantic::check::module_tree::{ModuleId, ModuleKind},
    semantic::check::namespace::ImportKind,
    shared::interner,
};

use super::{emit_span, Env, Diagnostics};

impl<'prog> Env<'prog> {
    // ── Pass 2a: Resolve imports ─────────────────────────

    pub(super) fn resolve_imports(&mut self, diags: &mut Diagnostics) {
        // First pass: collect (importer_id, span, resolved_target, kind)
        // Resolve each import's module path immediately.
        let mut resolved: Vec<(
            ModuleId<'prog>,
            SimpleSpan,
            Option<ModuleId<'prog>>,
            Spur,
            ImportKind<'prog>,
        )> = Vec::new();

        for (id, module) in self.modules.iter() {
            let ModuleKind::File(file) = module else {
                continue;
            };

            for item in file.program.items {
                match item {
                    ProgramItem::Import(ImportDecl::Wildcard { path, span }) => {
                        let segs: Vec<Spur> = path.segments.iter().map(|s| s.name).collect();
                        let target = self.resolve_path_by_segments(&segs);
                        let bound_name = *segs.last().expect("import path has at least one segment");
                        resolved.push((id, *span, target, bound_name, ImportKind::Wildcard));
                    }
                    ProgramItem::Import(ImportDecl::Selected { path, names }) => {
                        let segs: Vec<Spur> = path.segments.iter().map(|s| s.name).collect();
                        let target = self.resolve_path_by_segments(&segs);
                        let bound_name = *segs.last().expect("import path has at least one segment");

                        // Check visibility of each imported name via namespace lookup.
                        if let Some(target_id) = target
                            && let ModuleKind::File(target_file) = &self.modules[target_id]
                        {
                            for &name in *names {
                                if let Some(ast::Visibility::Private) =
                                    target_file.namespace.lookup_proc_visibility(name)
                                {
                                    let name_str = interner::resolve(name);
                                    emit_span(
                                        diags,
                                        path.span,
                                        format!(
                                            "`{name_str}` is private \
                                                 and cannot be imported"
                                        ),
                                    );
                                }
                            }
                        }

                        resolved.push((id, path.span, target, bound_name, ImportKind::Selected(names)));
                    }
                    _ => {}
                }
            }
        }

        // Second pass: apply imports (write to each module's namespace)
        for (importer_id, span, target, bound_name, kind) in &resolved {
            match target {
                Some(target_id) => {
                    let ModuleKind::File(file) = self.modules.get_mut(importer_id) else {
                        continue;
                    };
                    if file.namespace.insert_import(*target_id, *bound_name, *kind).is_some() {
                        let name_str = interner::resolve(*bound_name);
                        emit_span(
                            diags,
                            *span,
                            format!(
                                "`{name_str}` is already bound to a different \
                                 import in this file"
                            ),
                        );
                    }
                }
                None => {
                    emit_span(diags, *span, "module not found in import path");
                }
            }
        }
    }

    fn resolve_path_by_segments(&self, segs: &[Spur]) -> Option<ModuleId<'prog>> {
        let mut current = self.root_id;
        for &seg in segs {
            let ModuleKind::Folder(ref folder) = self.modules[current] else {
                return None;
            };
            current = *folder.children.get(&seg)?;
        }
        Some(current)
    }
}

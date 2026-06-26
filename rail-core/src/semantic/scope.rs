//! Scope management: per-namespace rib (scope) types.
//!
//! Ribs are modelled after rustc's scope-stack approach. Each scope boundary
//! (module, proc, composite, actor, block) pushes a new `Rib` onto the
//! relevant namespace stack (types, values, or states). Name lookup walks
//! the stack from innermost to outermost, stopping at the first hit.
//! Shadowing is automatic: an inner rib shadows outer names.

use std::collections::HashMap;

use lasso::Spur;

use super::resolution_error::ResolvedDef;

/// a single level in the scope stack, modelled after rustc's `Rib`.
///
/// each entry maps an interned name to the `ResolvedDef` it refers to.
/// `Rib` is crate-private; only `Resolver` pushes and pops it.
#[derive(Debug, Clone)]
pub(crate) struct Rib {
    pub(super) bindings: HashMap<Spur, ResolvedDef>,
}

impl Rib {
    pub(crate) fn new() -> Self {
        Rib {
            bindings: HashMap::new(),
        }
    }

    pub(crate) fn insert(&mut self, name: Spur, def: ResolvedDef) {
        self.bindings.insert(name, def);
    }

    pub(crate) fn lookup(&self, name: Spur) -> Option<&ResolvedDef> {
        self.bindings.get(&name)
    }
}

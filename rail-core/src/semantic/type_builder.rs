//! Interned type system for Rail.
//!
//! Defines [`Ty`] (an interned type reference), [`TyKind`] (the type
//! variants), and [`TypeInterner`] (a hash-consing arena-backed interner).
//!
//! This is the foundation module that [`super::error`] and
//! [`super::checker`] depend on.

use std::collections::HashMap;
use std::fmt;

use bumpalo::Bump;
use lasso::Spur;

// ── Interned type system ─────────────────────────────────────

/// An interned type handle — a reference into the bump arena.
pub type Ty<'tcx> = &'tcx TyKind<'tcx>;

#[derive(Debug, Clone, PartialEq)]
pub enum TyKind<'tcx> {
    Int,
    Float,
    Bool,
    String,
    Char,
    Unit,
    Never,
    Unknown,
    FnDef {
        params: &'tcx [Ty<'tcx>],
        ret: Ty<'tcx>,
    },
    Composite(Spur),
}

impl fmt::Display for TyKind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TyKind::Int => write!(f, "Int"),
            TyKind::Float => write!(f, "Float"),
            TyKind::Bool => write!(f, "Bool"),
            TyKind::String => write!(f, "String"),
            TyKind::Char => write!(f, "Char"),
            TyKind::Unit => write!(f, "Unit"),
            TyKind::Never => write!(f, "Never"),
            TyKind::Unknown => write!(f, "Unknown"),
            TyKind::FnDef { params, ret } => {
                let params_str: Vec<String> = params
                    .iter()
                    .map(std::string::ToString::to_string)
                    .collect();
                write!(f, "Fn({}) -> {ret}", params_str.join(", "))
            }
            TyKind::Composite(name) => {
                write!(f, "{}", crate::interner::resolve(*name))
            }
        }
    }
}

impl TyKind<'_> {
    /// Compute a hash for deduplication in the type interner.
    #[must_use]
    pub fn hash(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        std::mem::discriminant(self).hash(&mut hasher);

        match self {
            TyKind::FnDef { params, ret } => {
                for param in *params {
                    param.hash().hash(&mut hasher);
                }
                ret.hash().hash(&mut hasher);
            }
            TyKind::Composite(name) => {
                name.hash(&mut hasher);
            }
            _ => {}
        }

        hasher.finish()
    }
}

/// A hash-consing type interner backed by a bump arena.
///
/// Interns [`TyKind`] values into stable references, deduplicating
/// structurally identical types.
#[derive(Debug)]
pub struct TypeInterner<'tcx> {
    arena: &'tcx Bump,
    types: HashMap<u64, Ty<'tcx>>,
}

impl<'tcx> TypeInterner<'tcx> {
    /// Create a new type interner backed by the given bump arena.
    pub fn new(arena: &'tcx Bump) -> Self {
        TypeInterner {
            arena,
            types: HashMap::new(),
        }
    }

    /// Intern a [`TyKind`], returning a stable reference.
    ///
    /// Deduplicates structurally identical types using the hash from
    /// [`hash_tykind`] and [`PartialEq`] for collision checking.
    pub fn intern(&mut self, kind: TyKind<'tcx>) -> Ty<'tcx> {
        let hash = kind.hash();

        // Check for an existing matching type (hash collision guard).
        if let Some(existing) = self.types.get(&hash)
            && **existing == kind
        {
            return existing;
        }

        let ty: Ty<'tcx> = self.arena.alloc(kind);
        self.types.insert(hash, ty);
        ty
    }

    /// Intern each element of `kinds` and return a slice of the results.
    pub fn intern_slice(&mut self, kinds: &[TyKind<'tcx>]) -> &'tcx [Ty<'tcx>] {
        let tys: Vec<Ty<'tcx>> = kinds.iter().cloned().map(|k| self.intern(k)).collect();
        self.arena.alloc_slice_copy(&tys)
    }
}

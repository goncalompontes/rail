//! Constant-folded values — Value enum variants representing compile-time constants.
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::Arc;

use lasso::Spur;

use crate::parser::ast::Literal;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::semantic::ir::program::HirExpr;
use crate::semantic::ir::ty::{CompDef, DeviceDef, ProcDef, Ty};

/// A constant-folded value in the HIR.
///
/// Every type in the type system (`Ty`) has a corresponding `Value`
/// variant so that constant folding can uniformly represent:
/// - Scalar literals (Int, Float, Bool, String, Char, Unit)
/// - Procedure references
/// - Composite values with positional fields matching `CompDef.fields`
/// - Device values with positional fields matching `DeviceDef.fields`
///
/// `Value` replaces `ast::Literal` inside HIR expressions — the scalar
/// variants match the corresponding `Literal` variants, and the compound
/// variants extend beyond what `Literal` can represent.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// An integer constant.
    Int(i64),
    /// A boolean constant.
    Bool(bool),
    /// A floating-point constant.
    Float(f64),
    /// An interned string constant.
    String(Spur),
    /// A character constant.
    Char(char),
    /// Unit — the absence of a meaningful value.
    Unit,
    /// A reference to a procedure definition (used for proc-typed values).
    Proc(Id<ProcDef>),
    /// A composite value with positional fields (matches `CompDef.fields` order).
    Composite {
        /// The composite type definition.
        def: Id<CompDef>,
        /// Field values in positional order.
        fields: Arc<[Value]>,
    },
    /// A device value with positional fields (matches `DeviceDef.fields` order).
    Device {
        /// The device type definition.
        def: Id<DeviceDef>,
        /// Field values in positional order.
        fields: Arc<[Value]>,
    },
    /// Sentinel value for a pin that has not yet been assigned a VPIN
    /// by the hardware allocation pass.
    UnallocatedPin,
}

impl From<Literal> for Value {
    fn from(lit: Literal) -> Self {
        match lit {
            Literal::Int(v) => Self::Int(v),
            Literal::Float(v) => Self::Float(v),
            Literal::Bool(v) => Self::Bool(v),
            Literal::String(v) => Self::String(v),
            Literal::Char(v) => Self::Char(v),
            Literal::Unit => Self::Unit,
        }
    }
}

impl Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Discriminant first, so different variants never collide trivially.
        std::mem::discriminant(self).hash(state);

        match self {
            Value::Int(i) => i.hash(state),
            Value::Bool(b) => b.hash(state),
            Value::Float(f) => {
                // f64 has no Hash impl (NaN/±0.0 issues), so hash the bit pattern.
                let bits = if f.is_nan() {
                    f64::NAN.to_bits() // canonicalize all NaNs
                } else if *f == 0.0 {
                    0.0f64.to_bits() // canonicalize -0.0 to +0.0
                } else {
                    f.to_bits()
                };
                bits.hash(state);
            }
            Value::String(s) => s.hash(state),
            Value::Char(c) => c.hash(state),
            Value::Unit => {}
            Value::Proc(id) => id.hash(state),
            Value::Composite { def, fields } => {
                def.hash(state);
                fields.hash(state);
            }
            Value::Device { def, fields } => {
                def.hash(state);
                fields.hash(state);
            }
            Value::UnallocatedPin => {}
        }
    }
}

/// Derive `Ty` from a `Value` — returns the type that this value inhabits.
impl Value {
    #[must_use]
    pub fn ty(&self) -> Ty {
        match self {
            Self::Int(_) => Ty::Int,
            Self::Bool(_) => Ty::Bool,
            Self::Float(_) => Ty::Float,
            Self::String(_) => Ty::String,
            Self::Char(_) => Ty::Char,
            Self::Unit => Ty::Unit,
            Self::Proc(id) => Ty::Proc(*id),
            Self::Composite { def, .. } => Ty::Composite(*def),
            Self::Device { def, .. } => Ty::Device(*def),
            Self::UnallocatedPin => Ty::Pin,
        }
    }
}

// ── Intrinsic calls ───────────────────────────────────────

/// A call to a device-specific EXRAIL instruction. Defined in
/// `device_method.rs` alongside `DeviceMethod`, generated from one shared
/// table so the two can never drift apart — re-exported here to keep
/// this crate path stable.
pub use crate::semantic::ir::device_method::IntrinsicCall;


// ── Init bodies (top-level `new TypeName(args)` expressions) ─

/// The typed expression tree for a top-level init expression.
///
/// Top-level `let x = new TypeName(args)` bindings produce an `InitBody`
/// stored in `HirProgram.init_bodies`. The expression tree uses a flat
/// pool (same pattern as `ProcHir.exprs`) for uniformity with procedure
/// bodies, enabling folding and MIR lowering to handle them uniformly.
pub struct InitBody {
    /// Flat expression pool for this init expression tree.
    /// Includes all nested inline inits and field references.
    pub exprs: IdVec<HirExpr>,
    /// The root expression — a `MakeComposite` for constructors.
    pub root: Id<HirExpr>,
}

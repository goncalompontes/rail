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

/// A call to a device-specific EXRAIL instruction.
/// Each variant carries exactly the arguments its EXRAIL command needs.
#[derive(Clone)]
pub enum IntrinsicCall {
    TurnoutThrow {
        device: Id<HirExpr>,
    },
    TurnoutClose {
        device: Id<HirExpr>,
    },
    SignalRed {
        device: Id<HirExpr>,
    },
    SignalGreen {
        device: Id<HirExpr>,
    },
    SignalAmber {
        device: Id<HirExpr>,
    },
    SignalIsRed {
        device: Id<HirExpr>,
    },
    SignalIsGreen {
        device: Id<HirExpr>,
    },
    SignalIsAmber {
        device: Id<HirExpr>,
    },
    SensorWait {
        device: Id<HirExpr>,
    },
    SensorIsActive {
        device: Id<HirExpr>,
    },
    SensorAt {
        device: Id<HirExpr>,
    },
    SensorAfter {
        device: Id<HirExpr>,
        ms: Id<HirExpr>,
    },
    TurnoutIsClosed {
        device: Id<HirExpr>,
    },
    TurnoutIsThrown {
        device: Id<HirExpr>,
    },
    LocoForward {
        device: Id<HirExpr>,
        speed: Id<HirExpr>,
    },
    LocoReverse {
        device: Id<HirExpr>,
        speed: Id<HirExpr>,
    },
    LocoStop {
        device: Id<HirExpr>,
    },
    LocoSetSpeed {
        device: Id<HirExpr>,
        speed: Id<HirExpr>,
    },
    LocoFunctionOn {
        device: Id<HirExpr>,
        n: Id<HirExpr>,
    },
    LocoFunctionOff {
        device: Id<HirExpr>,
        n: Id<HirExpr>,
    },
}

impl std::fmt::Debug for IntrinsicCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TurnoutThrow { device } => f
                .debug_struct("TurnoutThrow")
                .field("device", &device.index())
                .finish(),
            Self::TurnoutClose { device } => f
                .debug_struct("TurnoutClose")
                .field("device", &device.index())
                .finish(),
            Self::SignalRed { device } => f
                .debug_struct("SignalRed")
                .field("device", &device.index())
                .finish(),
            Self::SignalGreen { device } => f
                .debug_struct("SignalGreen")
                .field("device", &device.index())
                .finish(),
            Self::SignalAmber { device } => f
                .debug_struct("SignalAmber")
                .field("device", &device.index())
                .finish(),
            Self::SensorWait { device } => f
                .debug_struct("SensorWait")
                .field("device", &device.index())
                .finish(),
            Self::SensorIsActive { device } => f
                .debug_struct("SensorIsActive")
                .field("device", &device.index())
                .finish(),
            Self::SensorAt { device } => f
                .debug_struct("SensorAt")
                .field("device", &device.index())
                .finish(),
            Self::SensorAfter { device, ms } => f
                .debug_struct("SensorAfter")
                .field("device", &device.index())
                .field("ms", &ms.index())
                .finish(),
            Self::SignalIsRed { device } => f
                .debug_struct("SignalIsRed")
                .field("device", &device.index())
                .finish(),
            Self::SignalIsGreen { device } => f
                .debug_struct("SignalIsGreen")
                .field("device", &device.index())
                .finish(),
            Self::SignalIsAmber { device } => f
                .debug_struct("SignalIsAmber")
                .field("device", &device.index())
                .finish(),
            Self::TurnoutIsClosed { device } => f
                .debug_struct("TurnoutIsClosed")
                .field("device", &device.index())
                .finish(),
            Self::TurnoutIsThrown { device } => f
                .debug_struct("TurnoutIsThrown")
                .field("device", &device.index())
                .finish(),
            Self::LocoForward { device, speed } => f
                .debug_struct("LocoForward")
                .field("device", &device.index())
                .field("speed", &speed.index())
                .finish(),
            Self::LocoReverse { device, speed } => f
                .debug_struct("LocoReverse")
                .field("device", &device.index())
                .field("speed", &speed.index())
                .finish(),
            Self::LocoStop { device } => f
                .debug_struct("LocoStop")
                .field("device", &device.index())
                .finish(),
            Self::LocoSetSpeed { device, speed } => f
                .debug_struct("LocoSetSpeed")
                .field("device", &device.index())
                .field("speed", &speed.index())
                .finish(),
            Self::LocoFunctionOn { device, n } => f
                .debug_struct("LocoFunctionOn")
                .field("device", &device.index())
                .field("n", &n.index())
                .finish(),
            Self::LocoFunctionOff { device, n } => f
                .debug_struct("LocoFunctionOff")
                .field("device", &device.index())
                .field("n", &n.index())
                .finish(),
        }
    }
}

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

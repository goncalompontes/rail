//! Type system — Ty, DeviceDef, ProcDef, CompDef, and device method definitions.
use lasso::Spur;
use smolvec::SmolVec;

use crate::core::id::Id;

/// The type of an expression in the Rail type system.
///
/// Primitives (`Int`, `Float`, `Bool`, `String`, `Char`) are represented
/// directly. User-defined composite types, procedure types, and device
/// types are referenced via [`Id`] handles into the definition store.
///
/// `Ty::Error` is a sentinel used by the type checker to suppress
/// cascading error messages — once a type error is detected, affected
/// expressions are assigned `Error` so that later passes (which expect
/// well-typed input) do not produce spurious diagnostics.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Ty {
    Int,
    Float,
    Bool,
    String,
    Char,
    Pin,
    Condition,
    Composite(Id<CompDef>),
    Proc(Id<ProcDef>),
    Device(Id<DeviceDef>),
    Error,
    #[default]
    Unit,
}

impl std::fmt::Display for Ty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ty::Int => write!(f, "Int"),
            Ty::Float => write!(f, "Float"),
            Ty::Bool => write!(f, "Bool"),
            Ty::String => write!(f, "String"),
            Ty::Char => write!(f, "Char"),
            Ty::Pin => write!(f, "Pin"),
            Ty::Condition => write!(f, "Condition"),
            Ty::Composite(id) => write!(f, "Composite({id:?})"),
            Ty::Proc(id) => write!(f, "Proc({id:?})"),
            Ty::Device(id) => write!(f, "Device({id:?})"),
            Ty::Error => write!(f, "<error>"),
            Ty::Unit => write!(f, "Unit"),
        }
    }
}

impl Ty {
    /// Returns `true` if this type represents a type error sentinel.
    #[must_use]
    pub fn is_error(self) -> bool {
        matches!(self, Ty::Error)
    }

    /// Returns `true` if this is a numeric type (Int or Float).
    #[must_use]
    pub fn is_numeric(self) -> bool {
        matches!(self, Ty::Int | Ty::Float)
    }

    /// Returns `true` if this type supports `==`/`!=` comparison.
    ///
    /// Primitives (`Int`, `Float`, `Bool`, `String`, `Char`) are
    /// comparable. `Pin` and `Condition` are excluded because they're not
    /// meant to be compared directly (a `Condition` must be consumed by an
    /// `if`). `Composite`, `Proc`, and `Device` are excluded because there
    /// is no lowering support for structural or reference equality on
    /// them — neither `const_fold_binary` nor `lower_expr` has an arm for
    /// it, so accepting these here would only defer the failure to
    /// codegen with a less clear `UnlowerableExpression` diagnostic.
    /// `Unit` is excluded as meaningless to compare. `Error` is not
    /// excluded here — callers should guard with `is_error()` first.
    #[must_use]
    pub fn is_comparable(self) -> bool {
        matches!(self, Ty::Int | Ty::Float | Ty::Bool | Ty::String | Ty::Char)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    #[default]
    Turnout,
    PinTurnout,
    DccTurnout,
    ServoTurnout,
    VirtualTurnout,
    Signal,
    DccSignal,
    ServoSignal,
    Sensor,
    Loco,
    ImplicitLoco,
    Roster,
    /// A raw output pin with no device-specific semantics — the generic,
    /// unambiguous way to reach every `PinCommand` variant (`SET`/`RESET`/
    /// `BLINK`/`FADE`/`SERVO`/`LATCH`/`UNLATCH`) for a VPIN that isn't
    /// logically owned by any specific device (e.g. route-alternation via
    /// `LATCH`/`UNLATCH`, matching real EXRAIL's own generic-VPIN family).
    GenericPin,
}

/// A device type definition in the Rail type system.
///
/// Devices represent physical model railroad hardware (turnouts, signals,
/// sensors, locomotives) and are defined in the standard library. Each
/// device has a [`DeviceKind`], a set of typed fields, methods that map
/// to EXRAIL hardware instructions, and optional VPIN pin requirements
/// for hardware allocation.
#[derive(Debug, Default)]
pub struct DeviceDef {
    pub kind: DeviceKind,
    pub fields: SmolVec<Field>,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
    /// Pin kind required for each field argument in a device MakeComposite expression.
    /// `None` means the field does not need a VPIN assignment.
    pub pin_requirements: Vec<Option<crate::codegen::hw::PinKind>>,
}

#[derive(Debug, Copy, Clone)]
pub struct Param(pub Spur, pub Ty);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ProcKind {
    #[default]
    Proc,
    Route,
    Automation,
}

#[derive(Debug, Clone, Copy)]
pub struct Field(pub Spur, pub Ty);

#[derive(Debug, Default, Clone, Copy)]
pub struct BindDef(pub Ty);

pub type BindId = Id<BindDef>;

/// A procedure definition in the Rail type system.
///
/// Procedures are the callable unit of Rail code. Each has a [`ProcKind`]
/// (plain procedure, route, or automation), a name, a parameter list with
/// associated binding IDs, and an optional return type annotation.
///
/// `ProcDef` is stored in the definition store and referenced by
/// [`Id<ProcDef>`] throughout the compiler.
#[derive(Debug, Default, Clone)]
pub struct ProcDef {
    pub kind: ProcKind,
    pub name: Spur,
    pub params: SmolVec<Param>,
    pub param_ids: SmolVec<BindId>,
    pub ret: Option<Ty>,
}

#[derive(Debug, Default)]
pub struct CompDef {
    pub fields: SmolVec<Field>,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
}

// ── Device methods ────────────────────────────────────

/// A method callable on a device type. Defined in `device_method.rs`
/// alongside `IntrinsicCall`, generated from one shared table so the two
/// can never drift apart — re-exported here to keep this crate path stable.
pub use crate::semantic::ir::device_method::DeviceMethod;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_kind_variants() {
        // All 5 device kinds exist and are constructable
        assert!(matches!(DeviceKind::Turnout, DeviceKind::Turnout));
        assert!(matches!(DeviceKind::Signal, DeviceKind::Signal));
        assert!(matches!(DeviceKind::Sensor, DeviceKind::Sensor));
        assert!(matches!(DeviceKind::Loco, DeviceKind::Loco));
        assert!(matches!(DeviceKind::Roster, DeviceKind::Roster));
    }

    #[test]
    fn device_kind_default_is_turnout() {
        assert_eq!(DeviceKind::default(), DeviceKind::Turnout);
    }

    #[test]
    fn device_def_construction() {
        let def = DeviceDef {
            kind: DeviceKind::Sensor,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        };
        assert_eq!(def.kind, DeviceKind::Sensor);
        assert!(def.methods.is_empty());
    }

    #[test]
    fn device_def_default_has_empty_methods() {
        let def = DeviceDef::default();
        assert_eq!(def.kind, DeviceKind::Turnout);
        assert!(def.methods.is_empty());
    }
}

use lasso::Spur;
use smolvec::SmolVec;

use crate::recode::id_vec::Id;

#[derive(Debug, Default, Clone, Copy)]
pub enum Ty {
    Int,
    Float,
    Bool,
    String,
    Char,
    Composite(Id<CompDef>),
    Proc(Id<ProcDef>),
    Device(Id<DeviceDef>),
    Error,
    #[default]
    Unit,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    #[default]
    Turnout,
    Signal,
    Sensor,
    Loco,
    ImplicitLoco,
    Roster,
}

#[derive(Debug, Default)]
pub struct DeviceDef {
    pub kind: DeviceKind,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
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

#[derive(Debug, Default)]
pub struct ProcDef {
    pub kind: ProcKind,
    pub params: SmolVec<Param>,
    pub ret: Option<Ty>,
}

#[derive(Debug, Clone, Copy)]
pub struct Field(pub Spur, pub Ty);

#[derive(Debug, Default)]
pub struct CompDef {
    pub fields: SmolVec<Field>,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct BindDef(pub Ty);

pub type BindId = Id<BindDef>;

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
            methods: SmolVec::new(),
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

use crate::recode::id_vec::{Id, IdVec};
use crate::recode::ty::{BindDef, CompDef, DeviceDef, ProcDef, Ty};

// A storage of the actual definitions
#[derive(Debug)]
pub struct DefStore {
    comps: IdVec<CompDef>,
    procs: IdVec<ProcDef>,
    binds: IdVec<BindDef>,
    devices: IdVec<DeviceDef>,
}

impl Default for DefStore {
    fn default() -> Self {
        Self::new()
    }
}

impl DefStore {
    #[must_use]
    pub fn new() -> Self {
        Self {
            comps: IdVec::new(),
            procs: IdVec::new(),
            binds: IdVec::new(),
            devices: IdVec::new(),
        }
    }
    #[must_use]
    pub fn allocate_comp(&mut self) -> Id<CompDef> {
        self.comps.allocate()
    }
    #[must_use]
    pub fn allocate_proc(&mut self) -> Id<ProcDef> {
        self.procs.allocate()
    }
    #[must_use]
    pub fn allocate_bind(&mut self) -> Id<BindDef> {
        self.binds.allocate()
    }

    pub fn define_comp(&mut self, id: &Id<CompDef>, def: CompDef) {
        self.comps.assign(id, def);
    }
    pub fn define_proc(&mut self, id: &Id<ProcDef>, def: ProcDef) {
        self.procs.assign(id, def);
    }
    pub fn define_bind(&mut self, id: &Id<BindDef>, def: BindDef) {
        self.binds.assign(id, def);
    }

    #[must_use]
    pub fn insert_proc(&mut self, def: ProcDef) -> Id<ProcDef> {
        self.procs.insert(def)
    }

    #[must_use]
    pub fn insert_comp(&mut self, def: CompDef) -> Id<CompDef> {
        self.comps.insert(def)
    }

    #[must_use]
    pub fn insert_bind(&mut self, def: BindDef) -> Id<BindDef> {
        self.binds.insert(def)
    }

    #[must_use]
    pub fn comp(&self, id: Id<CompDef>) -> &CompDef {
        self.comps.get(&id)
    }
    #[must_use]
    pub fn proc(&self, id: Id<ProcDef>) -> &ProcDef {
        self.procs.get(&id)
    }
    #[must_use]
    pub fn bind(&self, id: Id<BindDef>) -> &BindDef {
        self.binds.get(&id)
    }

    /// Reserve a slot for a new [`DeviceDef`] and return its [`Id`].
    #[must_use]
    pub fn allocate_device(&mut self) -> Id<DeviceDef> {
        self.devices.allocate()
    }

    /// Fill a previously-allocated device slot with a [`DeviceDef`].
    pub fn define_device(&mut self, id: &Id<DeviceDef>, def: DeviceDef) {
        self.devices.assign(id, def);
    }

    /// Allocate and fill a device slot in one operation.
    #[must_use]
    pub fn insert_device(&mut self, def: DeviceDef) -> Id<DeviceDef> {
        self.devices.insert(def)
    }

    /// Read a device definition by its [`Id`].
    ///
    /// # Panics
    ///
    /// Panics in debug builds if the slot was never assigned.
    #[must_use]
    pub fn proc_mut(&mut self, id: Id<ProcDef>) -> &mut ProcDef {
        self.procs.get_mut(&id)
    }

    #[must_use]
    pub fn device(&self, id: Id<DeviceDef>) -> &DeviceDef {
        self.devices.get(&id)
    }

    /// Safe read — returns `None` if the slot is empty (not yet inferred).
    /// Never panics.
    #[must_use]
    pub fn try_bind(&self, id: Id<BindDef>) -> Option<Ty> {
        self.binds.try_get(&id).copied().map(|bd| bd.0)
    }
}

#[cfg(test)]
mod tests {
    use lasso::Spur;
    use smolvec::SmolVec;

    use super::*;
    use crate::recode::ty::{DeviceKind, ProcKind};

    #[test]
    fn device_def_round_trip() {
        let mut store = DefStore::new();
        let id = store.allocate_device();
        let def = DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
        };
        store.define_device(&id, def);
        let retrieved = store.device(id);
        assert_eq!(retrieved.kind, DeviceKind::Turnout);
        assert!(retrieved.methods.is_empty());
    }

    #[test]
    fn device_def_with_methods() {
        let mut store = DefStore::new();

        let method1_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::interner::intern("test_method"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: None,
        });
        let method2_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::interner::intern("test_method"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: None,
        });

        let mut methods = SmolVec::new();
        methods.push((intern("red"), method1_id));
        methods.push((intern("green"), method2_id));

        let id = store.allocate_device();
        let def = DeviceDef {
            kind: DeviceKind::Signal,
            fields: SmolVec::new(),
            methods,
        };
        store.define_device(&id, def);
        let retrieved = store.device(id);
        assert_eq!(retrieved.kind, DeviceKind::Signal);
        assert_eq!(retrieved.methods.len(), 2);
    }

    #[test]
    fn insert_device_returns_id() {
        let mut store = DefStore::new();
        let def = DeviceDef {
            kind: DeviceKind::Loco,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
        };
        let id = store.insert_device(def);
        let retrieved = store.device(id);
        assert_eq!(retrieved.kind, DeviceKind::Loco);
    }

    fn intern(s: &str) -> Spur {
        crate::interner::intern(s)
    }
}

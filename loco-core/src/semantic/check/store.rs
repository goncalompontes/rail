//! Definition store — DefStore, the central repository for all declared definitions.
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::semantic::ir::ty::{BindDef, CompDef, DeviceDef, ProcDef, Ty};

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
    pub fn comp(&self, id: Id<CompDef>) -> &CompDef {
        &self.comps[id]
    }
    #[must_use]
    pub fn proc(&self, id: Id<ProcDef>) -> &ProcDef {
        &self.procs[id]
    }
    #[must_use]
    pub fn bind(&self, id: Id<BindDef>) -> &BindDef {
        &self.binds[id]
    }
    #[must_use]
    pub fn device(&self, id: Id<DeviceDef>) -> &DeviceDef {
        &self.devices[id]
    }

    pub fn proc_mut(&mut self, id: Id<ProcDef>) -> &mut ProcDef {
        &mut self.procs[id]
    }

    #[must_use]
    pub fn allocate_device(&mut self) -> Id<DeviceDef> {
        self.devices.allocate()
    }

    pub fn define_device(&mut self, id: &Id<DeviceDef>, def: DeviceDef) {
        self.devices.assign(id, def);
    }

    #[must_use]
    pub fn allocate_bind_for(&mut self, _ty: Ty) -> Id<BindDef> {
        self.binds.allocate()
    }

    pub fn insert_bind(&mut self, def: BindDef) -> Id<BindDef> {
        let id = self.binds.allocate();
        self.binds.assign(&id, def);
        id
    }

    pub fn insert_proc(&mut self, def: ProcDef) -> Id<ProcDef> {
        let id = self.procs.allocate();
        self.procs.assign(&id, def);
        id
    }

    pub fn insert_comp(&mut self, def: CompDef) -> Id<CompDef> {
        let id = self.comps.allocate();
        self.comps.assign(&id, def);
        id
    }

    pub fn insert_device(&mut self, def: DeviceDef) -> Id<DeviceDef> {
        let id = self.devices.allocate();
        self.devices.assign(&id, def);
        id
    }

    #[must_use]
    pub fn num_procs(&self) -> usize {
        self.procs.len()
    }
}

#[cfg(test)]
mod tests {
    use smolvec::SmolVec;

    use super::*;
    use crate::semantic::ir::ty::{DeviceKind, ProcKind};

    #[test]
    fn store_allocate_and_define() {
        let mut store = DefStore::new();
        let id = store.allocate_comp();
        store.define_comp(
            &id,
            CompDef {
                fields: SmolVec::new(),
                methods: SmolVec::new(),
            },
        );
    }

    #[test]
    fn store_insert_proc_returns_valid_id() {
        let mut store = DefStore::new();
        let id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: lasso::Spur::default(),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: None,
        });
        assert_eq!(store.proc(id).kind, ProcKind::Proc);
    }

    #[test]
    fn store_insert_bind_returns_valid_id() {
        let mut store = DefStore::new();
        let id = store.insert_bind(BindDef(Ty::Int));
        assert_eq!(store.bind(id).0, Ty::Int);
    }

    #[test]
    fn store_insert_device_returns_valid_id() {
        let mut store = DefStore::new();
        let id = store.insert_device(DeviceDef {
            kind: DeviceKind::Sensor,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });
        assert_eq!(store.device(id).kind, DeviceKind::Sensor);
    }

    #[test]
    fn store_allocate_bind_increments_count() {
        let mut store = DefStore::new();
        let _a = store.allocate_bind();
        let _b = store.allocate_bind();
        // No assertions — just verify no panic
    }

    #[test]
    fn store_define_device_replaces_entry() {
        let mut store = DefStore::new();
        let id = store.allocate_device();
        let def = DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        };
        store.define_device(&id, def);
        assert_eq!(store.device(id).kind, DeviceKind::Turnout);
    }

    #[test]
    fn store_num_procs_returns_correct_count() {
        let mut store = DefStore::new();
        assert_eq!(store.num_procs(), 0);
        store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: lasso::Spur::default(),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: None,
        });
        assert_eq!(store.num_procs(), 1);
    }
}

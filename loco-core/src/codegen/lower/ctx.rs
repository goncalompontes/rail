//! Lowering context — LowerCtx struct and device ID resolution helpers.
use std::collections::HashMap;

use crate::codegen::ir::*;
use crate::codegen::types::*;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::ir::program::HirProgram;
use crate::semantic::ir::program::{HirExpr, HirExprKind};
use crate::semantic::ir::ty::{BindDef, DeviceDef, ProcDef};
use crate::semantic::ir::value::Value;

use super::super::hw::allocator::AllocationResult;

/// Contextual state threaded through the HIR→EXRAIL lowering pass.
pub struct LowerCtx<'a> {
    pub program: &'a HirProgram,
    pub allocation: &'a AllocationResult,
    pub next_seq_id: SequenceId,
    pub next_turnout_id: TurnoutId,
    pub next_signal_id: SignalId,
    pub next_sensor_id: SensorId,
    pub next_loco_id: LocoId,
    pub turnout_map: HashMap<Id<DeviceDef>, TurnoutId>,
    pub signal_map: HashMap<Id<DeviceDef>, SignalId>,
    pub sensor_map: HashMap<Id<DeviceDef>, SensorId>,
    pub loco_map: HashMap<Id<DeviceDef>, LocoId>,
    /// Per-instance bind maps — BindRef lookups use these.
    pub bind_turnout_map: HashMap<Id<BindDef>, TurnoutId>,
    pub bind_signal_map: HashMap<Id<BindDef>, SignalId>,
    pub bind_sensor_map: HashMap<Id<BindDef>, SensorId>,
    pub bind_loco_map: HashMap<Id<BindDef>, LocoId>,
    pub proc_seq_map: HashMap<Id<ProcDef>, SequenceId>,
    pub errors: Vec<LowerError>,
}

/// The result of resolving a device-condition-method call to the id it
/// identifies — shared between `if`-condition resolution
/// (`codegen/lower/expr.rs`'s `resolve_if_condition`) and event-handler
/// trigger resolution (`codegen/lower/events.rs`'s `resolve_event_trigger`)
/// via `LowerCtx::resolve_device_condition`, so the actual "read the id
/// off the HIR device expr" logic lives in exactly one place.
pub(super) enum DeviceCondition {
    Red(SignalId),
    Amber(SignalId),
    Green(SignalId),
    Closed(TurnoutId),
    Thrown(TurnoutId),
    Active(VPin),
}

impl<'a> LowerCtx<'a> {
    pub fn new(program: &'a HirProgram, allocation: &'a AllocationResult) -> Self {
        Self {
            program,
            allocation,
            next_seq_id: SequenceId::first(),
            next_turnout_id: TurnoutId::new_checked(1),
            next_signal_id: SignalId::new_checked(1),
            next_sensor_id: SensorId::new_checked(1),
            next_loco_id: LocoId::new_checked(1),
            turnout_map: HashMap::new(),
            signal_map: HashMap::new(),
            sensor_map: HashMap::new(),
            loco_map: HashMap::new(),
            bind_turnout_map: HashMap::new(),
            bind_signal_map: HashMap::new(),
            bind_sensor_map: HashMap::new(),
            bind_loco_map: HashMap::new(),
            proc_seq_map: HashMap::new(),
            errors: Vec::new(),
        }
    }

    // ── Device ID Resolution Helpers ─────────────────────────────

    pub fn read_turnout_id(&mut self, exprs: &IdVec<HirExpr>, device: Id<HirExpr>) -> TurnoutId {
        match &exprs[device].kind {
            HirExprKind::BindRef { id: bind_id, .. } => self
                .bind_turnout_map
                .get(bind_id)
                .copied()
                .unwrap_or_else(|| TurnoutId::new_checked(1)),
            HirExprKind::Const(Value::Device { def, .. }) => self
                .turnout_map
                .get(def)
                .copied()
                .unwrap_or_else(|| TurnoutId::new_checked(1)),
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnresolvedDevice,
                    exprs[device].span,
                ));
                TurnoutId::new_checked(1)
            }
        }
    }

    pub fn read_signal_id(&mut self, exprs: &IdVec<HirExpr>, device: Id<HirExpr>) -> SignalId {
        match &exprs[device].kind {
            HirExprKind::BindRef { id: bind_id, .. } => self
                .bind_signal_map
                .get(bind_id)
                .copied()
                .unwrap_or_else(|| SignalId::new_checked(1)),
            HirExprKind::Const(Value::Device { def, .. }) => self
                .signal_map
                .get(def)
                .copied()
                .unwrap_or_else(|| SignalId::new_checked(1)),
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnresolvedDevice,
                    exprs[device].span,
                ));
                SignalId::new_checked(1)
            }
        }
    }

    pub fn read_loco_id(&mut self, exprs: &IdVec<HirExpr>, device: Id<HirExpr>) -> LocoId {
        match &exprs[device].kind {
            HirExprKind::BindRef { id: bind_id, .. } => self
                .bind_loco_map
                .get(bind_id)
                .copied()
                .unwrap_or_else(|| LocoId::new_checked(1)),
            HirExprKind::Const(Value::Device { def, .. }) => self
                .loco_map
                .get(def)
                .copied()
                .unwrap_or_else(|| LocoId::new_checked(1)),
            // A bare literal DCC address, e.g. `send 42 foo();`.
            HirExprKind::Const(Value::Int(addr)) => u16::try_from(*addr)
                .ok()
                .and_then(LocoId::new)
                .unwrap_or_else(|| {
                    self.errors.push(LowerError::new(
                        LowerErrorKind::FieldError,
                        exprs[device].span,
                    ));
                    LocoId::new_checked(1)
                }),
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnresolvedDevice,
                    exprs[device].span,
                ));
                LocoId::new_checked(1)
            }
        }
    }

    pub fn read_vpin(&mut self, exprs: &IdVec<HirExpr>, device: Id<HirExpr>) -> VPin {
        self.read_vpin_at_field(exprs, device, 0)
    }

    /// Like `read_vpin`, but reads a specific field index — for devices
    /// with more than one `Pin` field (e.g. `signal`'s `red_pin`/
    /// `amber_pin`/`green_pin` at indices 0/1/2).
    pub fn read_vpin_at_field(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
        field_idx: usize,
    ) -> VPin {
        match &exprs[device].kind {
            HirExprKind::BindRef { id: bind_id, .. } => {
                let fields = self.program.init_bodies.get(*bind_id).and_then(|body| {
                    if let HirExprKind::Const(Value::Device { fields, .. }) =
                        &body.exprs[body.root].kind
                    {
                        Some(fields.clone())
                    } else {
                        None
                    }
                });
                if let Some(fields) = fields {
                    self.read_vpin_from_fields(exprs, &fields, device, field_idx)
                } else {
                    VPin::new_checked(0)
                }
            }
            HirExprKind::Const(Value::Device { fields, .. }) => {
                self.read_vpin_from_fields(exprs, fields, device, field_idx)
            }
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnresolvedDevice,
                    exprs[device].span,
                ));
                VPin::new_checked(0)
            }
        }
    }

    fn read_vpin_from_fields(
        &mut self,
        exprs: &IdVec<HirExpr>,
        fields: &[Value],
        device: Id<HirExpr>,
        field_idx: usize,
    ) -> VPin {
        let (vpin, already_errored) = match fields.get(field_idx) {
            Some(Value::Int(n)) => (i16::try_from(*n).ok().and_then(VPin::new), false),
            Some(Value::UnallocatedPin) => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnallocatedPin,
                    exprs[device].span,
                ));
                (None, true)
            }
            _ => (None, false),
        };
        match vpin {
            Some(vpin) => vpin,
            None if !already_errored => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::FieldError,
                    exprs[device].span,
                ));
                VPin::new_checked(0)
            }
            None => VPin::new_checked(0),
        }
    }
}

// ── ID Allocators ────────────────────────────────────────────

impl<'a> LowerCtx<'a> {
    /// Allocate the next sequence ID, returning `None` if exhausted.
    pub fn allocate_seq_id(&mut self) -> Option<SequenceId> {
        let id = self.next_seq_id;
        self.next_seq_id = id.next()?;
        Some(id)
    }

    pub fn alloc_turnout_id(&mut self) -> Option<TurnoutId> {
        let id = self.next_turnout_id;
        self.next_turnout_id = TurnoutId::new(self.next_turnout_id.get() + 1)?;
        Some(id)
    }

    pub fn alloc_signal_id(&mut self) -> Option<SignalId> {
        let id = self.next_signal_id;
        self.next_signal_id = SignalId::new(self.next_signal_id.get() + 1)?;
        Some(id)
    }

    pub fn alloc_sensor_id(&mut self) -> Option<SensorId> {
        let id = self.next_sensor_id;
        self.next_sensor_id = SensorId::new(self.next_sensor_id.get() + 1)?;
        Some(id)
    }

    pub fn alloc_loco_id(&mut self) -> Option<LocoId> {
        let id = self.next_loco_id;
        self.next_loco_id = LocoId::new(self.next_loco_id.get() + 1)?;
        Some(id)
    }
}

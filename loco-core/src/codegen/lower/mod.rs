//! HIR→EXRAIL lowering pass.
//!
//! Walks the optimized HirProgram (with allocated VPINs, const-folded device
//! values, and resolved IntrinsicCalls) and produces an ExrailProgram.
//!
//! ## Pass Structure
//!
//! - **Pass 0**: Device definitions from init bodies
//! - **Pass 1**: Procedure bodies → sequences, startup → SEQUENCE(0)
//!
//! ## Module Layout
//!
//! - `ctx` — [`LowerCtx`] struct, constructor, ID allocation, device ID resolution
//! - `device` — Device definition lowering (init bodies → [`ExrailDefinition`])
//! - `events` — Event handler trigger resolution and lowering
//! - `expr` — Expression, statement, block, and intrinsic-call lowering
//! - `sequence` — Procedure/route/automation and startup sequence lowering

pub mod ctx;
pub mod device;
pub mod events;
pub mod expr;
pub mod hal;
pub mod sequence;

// ── Re-exports ───────────────────────────────────────────────

pub use ctx::LowerCtx;
pub use device::*;
pub use hal::lower_hal_declarations;
pub use sequence::*;

use crate::codegen::hw::allocator::AllocationResult;
use crate::error::LowerError;
use crate::semantic::ir::program::HirProgram;

use super::ir::*;

/// Lower the optimized HIR program to an EXRAIL program.
///
/// Takes the HW allocation result so hardware mapping info is available.
///
/// Returns an error vector if lowering encountered unrecoverable
/// constructs (non-const devices, unresolved references, etc.).
impl HirProgram {
    pub fn lower_to_exrail(
        &self,
        allocation: &AllocationResult,
    ) -> Result<ExrailProgram, Vec<LowerError>> {
        let mut ctx = LowerCtx::new(self, allocation);

        // Pass -1: HAL board declarations — must precede any VPIN-using
        // definition/sequence so a human reading myAutomation.h sees the
        // boards declared before anything references their pins (EXRAIL's
        // own multi-pass parser doesn't require this ordering, but it
        // matches hand-written convention).
        let mut items = lower_hal_declarations(allocation);

        // Pass 0: Device definitions from init bodies
        items.extend(ctx.lower_init_bodies());

        // Pass 1: Procedure sequences
        items.extend(ctx.lower_all_procs());

        // Pass 1b: Startup block as SEQUENCE(0)
        if let Some(startup) = ctx.lower_startup() {
            items.push(startup);
        }

        // Pass 1c: Event handlers
        items.extend(ctx.lower_event_handlers());

        if ctx.errors.is_empty() {
            Ok(ExrailProgram { items })
        } else {
            Err(ctx.errors)
        }
    }
}

// ── Re-export the EXRAIL IR and types from parent modules ────

// These `pub use` aliases make the types available at the same paths
// as before for callers that import from `codegen::lower::*`.
pub use super::ir::*;
pub use super::types::*;

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::id::Id;
    use crate::core::id_map::IdMap;
    use crate::core::id_vec::IdVec;
    use crate::error::LowerErrorKind;
    use crate::parser::ast::BinaryOp;
    use crate::semantic::check::store::DefStore;
    use crate::semantic::ir::program::{
        HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt, HirTerminator,
    };
    use crate::semantic::ir::ty::{BindDef, DeviceDef, DeviceKind, ProcDef, ProcKind, Ty};
    use crate::semantic::ir::value::{InitBody, IntrinsicCall, Value};
    use smolvec::SmolVec;

    #[test]
    fn lower_turnout_definition() {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });

        let mut exprs = IdVec::new();
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(42)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };

        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };

        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok(), "lower_to_exrail failed: {:?}", result.err());
        let exrail = result.unwrap();
        assert_eq!(exrail.items.len(), 1, "expected 1 item");
        match &exrail.items[0] {
            ExrailItem::Definition(ExrailDefinition::PinTurnout { id, vpin, .. }) => {
                assert_eq!(id.get(), 1, "expected TurnoutId 1");
                assert_eq!(vpin.get(), 42, "expected VPIN 42");
            }
            other => panic!("expected PinTurnout definition, got {:?}", other),
        }
    }

    #[test]
    fn lower_loco_roster_with_address() {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Loco,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });

        let mut exprs = IdVec::new();
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(3)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };

        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };

        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok(), "lower_to_exrail failed: {:?}", result.err());
        let exrail = result.unwrap();
        assert_eq!(exrail.items.len(), 1, "expected 1 item");
        match &exrail.items[0] {
            ExrailItem::Definition(ExrailDefinition::Roster {
                id,
                name,
                functions,
            }) => {
                assert_eq!(id.get(), 3, "expected LocoId 3 from DCC address");
                assert_eq!(name, "loco_3", "expected default name");
                assert_eq!(
                    functions, "",
                    "expected empty functions string (no Rail syntax for it yet)"
                );
            }
            other => panic!("expected Roster definition, got {:?}", other),
        }
    }

    #[test]
    fn lower_turnout_throw_intrinsic() {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });

        // Init body for the device binding
        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(5)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id,
            InitBody {
                exprs: init_exprs,
                root: init_root,
            },
        );

        // Proc body with TurnoutThrow intrinsic
        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(5)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let throw_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::TurnoutThrow {
                device: device_expr,
            }),
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(throw_expr)],
            terminator: HirTerminator::Unit,
        };
        let mut proc_bodies = IdMap::new();
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );

        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };

        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok(), "lower_to_exrail failed: {:?}", result.err());
        let exrail = result.unwrap();
        // Should have: PinTurnout definition + Sequence with THROW
        assert_eq!(
            exrail.items.len(),
            2,
            "expected 2 items (definition + sequence)"
        );
        // Check the sequence has THROW(1)
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1, "expected 1 statement");
                match &block.stmts[0] {
                    ExrailStmt::Turnout(TurnoutCommand::Throw { turnout_id }) => {
                        assert_eq!(turnout_id.get(), 1, "expected TurnoutId 1");
                    }
                    other => panic!("expected Throw, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    fn lower_loco_intrinsic(
        make_call: impl FnOnce(Id<HirExpr>, &mut IdVec<HirExpr>) -> HirExprKind,
    ) -> Result<ExrailProgram, Vec<LowerError>> {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Loco,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });

        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(3)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id,
            InitBody {
                exprs: init_exprs,
                root: init_root,
            },
        );

        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(3)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let call_kind = make_call(device_expr, &mut body_exprs);
        let call_expr = body_exprs.insert(HirExpr {
            kind: call_kind,
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(call_expr)],
            terminator: HirTerminator::Unit,
        };
        let mut proc_bodies = IdMap::new();
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );

        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        program.lower_to_exrail(&allocation)
    }

    #[test]
    fn lower_loco_forward_emits_xfwd_no_setloco() {
        let exrail = lower_loco_intrinsic(|device, exprs| {
            let speed = exprs.insert(HirExpr {
                kind: HirExprKind::Const(Value::Int(80)),
                ty: Ty::Int,
                span: crate::shared::span::dummy_span(0..0),
            });
            HirExprKind::IntrinsicCall(IntrinsicCall::LocoForward { device, speed })
        })
        .expect("lower_to_exrail should succeed");

        // items: [Roster definition, Sequence]
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(
                    block.stmts.len(),
                    1,
                    "expected a single XFWD, got {:?}",
                    block.stmts
                );
                match &block.stmts[0] {
                    ExrailStmt::RemoteLoco(RemoteLocoCommand::Fwd { loco_id, speed }) => {
                        assert_eq!(loco_id.get(), 3, "expected XFWD(3, ...)");
                        assert_eq!(speed.get(), 80, "expected XFWD(3, 80)");
                    }
                    other => panic!("expected RemoteLoco::Fwd, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    #[test]
    fn lower_loco_function_on_emits_xfon() {
        let exrail = lower_loco_intrinsic(|device, exprs| {
            let n = exprs.insert(HirExpr {
                kind: HirExprKind::Const(Value::Int(2)),
                ty: Ty::Int,
                span: crate::shared::span::dummy_span(0..0),
            });
            HirExprKind::IntrinsicCall(IntrinsicCall::LocoFunctionOn { device, n })
        })
        .expect("lower_to_exrail should succeed");

        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::RemoteLoco(RemoteLocoCommand::Fon { loco_id, func }) => {
                        assert_eq!(loco_id.get(), 3, "expected XFON(3, ...)");
                        assert_eq!(func.get(), 2, "expected XFON(3, 2)");
                    }
                    other => panic!("expected RemoteLoco::Fon, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    /// `stop()`/`set_speed()` on a device-bound (explicit) loco have no
    /// EXRAIL explicit-cab form (no XSTOP/XSPEED) and are unsupported —
    /// see the comment on `IntrinsicCall::LocoStop`'s lowering arm.
    #[test]
    fn lower_loco_stop_is_unsupported() {
        let result = lower_loco_intrinsic(|device, _exprs| {
            HirExprKind::IntrinsicCall(IntrinsicCall::LocoStop { device })
        });
        let errors = result.expect_err("loco.stop() on a device binding should error");
        assert!(
            matches!(errors[0].kind, LowerErrorKind::NotYetSupported),
            "expected NotYetSupported, got {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn lower_loco_set_speed_is_unsupported() {
        let result = lower_loco_intrinsic(|device, exprs| {
            let speed = exprs.insert(HirExpr {
                kind: HirExprKind::Const(Value::Int(50)),
                ty: Ty::Int,
                span: crate::shared::span::dummy_span(0..0),
            });
            HirExprKind::IntrinsicCall(IntrinsicCall::LocoSetSpeed { device, speed })
        });
        let errors = result.expect_err("loco.set_speed() on a device binding should error");
        assert!(
            matches!(errors[0].kind, LowerErrorKind::NotYetSupported),
            "expected NotYetSupported, got {:?}",
            errors[0].kind
        );
    }

    /// Build a proc body with a single sensor-device intrinsic call, and
    /// return the lowered EXRAIL program. Shared by the `at`/`after` tests.
    fn lower_sensor_intrinsic(
        vpin: i64,
        make_call: impl FnOnce(Id<HirExpr>, &mut IdVec<HirExpr>) -> HirExprKind,
    ) -> ExrailProgram {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Sensor,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: Vec::new(),
        });

        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(vpin)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id,
            InitBody {
                exprs: init_exprs,
                root: init_root,
            },
        );

        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                fields: vec![Value::Int(vpin)].into(),
            }),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let call_kind = make_call(device_expr, &mut body_exprs);
        let call_expr = body_exprs.insert(HirExpr {
            kind: call_kind,
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(call_expr)],
            terminator: HirTerminator::Unit,
        };
        let mut proc_bodies = IdMap::new();
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );

        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        program
            .lower_to_exrail(&allocation)
            .expect("lower_to_exrail should succeed")
    }

    #[test]
    fn lower_sensor_at_emits_at() {
        let exrail = lower_sensor_intrinsic(7, |device, _exprs| {
            HirExprKind::IntrinsicCall(IntrinsicCall::SensorAt { device })
        });
        assert_eq!(exrail.items.len(), 1, "sensors emit no definition item");
        match &exrail.items[0] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::Wait(WaitCommand::At { vpin }) => {
                        assert_eq!(vpin.get(), 7, "expected AT(7)");
                    }
                    other => panic!("expected Wait::At, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    #[test]
    fn lower_sensor_after_emits_after_with_debounce() {
        let exrail = lower_sensor_intrinsic(7, |device, exprs| {
            let ms = exprs.insert(HirExpr {
                kind: HirExprKind::Const(Value::Int(500)),
                ty: Ty::Int,
                span: crate::shared::span::dummy_span(0..0),
            });
            HirExprKind::IntrinsicCall(IntrinsicCall::SensorAfter { device, ms })
        });
        assert_eq!(exrail.items.len(), 1, "sensors emit no definition item");
        match &exrail.items[0] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::Wait(WaitCommand::After {
                        vpin,
                        debounce_ms: Some(ms),
                    }) => {
                        assert_eq!(vpin.get(), 7, "expected AFTER(7, ...)");
                        assert_eq!(ms.get(), 500, "expected AFTER(7, 500)");
                    }
                    other => panic!("expected Wait::After, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    /// Build a program with an empty `proc target()` and a `proc main()`
    /// whose single statement is produced by `make_main_stmt`, given the
    /// `Call` expr id referencing `target` (with the given `args`) and the
    /// main proc's expr pool to allocate further nodes into. Returns the
    /// lowered `ExrailProgram`; `target`'s sequence is always item 0 and
    /// `main`'s is item 1 (insertion order == lowering order).
    fn lower_launch_fork_send(
        args: Vec<Id<HirExpr>>,
        make_main_stmt: impl FnOnce(Id<HirExpr>, &mut IdVec<HirExpr>) -> HirStmt,
    ) -> ExrailProgram {
        let mut store = DefStore::new();
        let target_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("target"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        let target_body = HirProc {
            kind: ProcKind::Proc,
            params: SmolVec::new(),
            body: HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            },
        };

        let mut main_exprs = IdVec::new();
        let call_expr = main_exprs.insert(HirExpr {
            kind: HirExprKind::Call {
                callee: target_id,
                args: args.into(),
            },
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let main_stmt = make_main_stmt(call_expr, &mut main_exprs);

        let main_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("main"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });

        let mut proc_bodies = IdMap::new();
        proc_bodies.insert(target_id, target_body);
        proc_bodies.insert(
            main_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: HirBlock {
                    exprs: main_exprs,
                    stmts: vec![main_stmt],
                    terminator: HirTerminator::Unit,
                },
            },
        );

        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies: IdMap::new(),
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        program
            .lower_to_exrail(&allocation)
            .expect("lower_to_exrail should succeed")
    }

    #[test]
    fn lower_launch_emits_start() {
        let exrail = lower_launch_fork_send(vec![], |call_expr, _exprs| HirStmt::Launch {
            call: call_expr,
        });
        // items[0] = target's SEQUENCE(1), items[1] = main's SEQUENCE(2)
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::ControlFlow(ControlFlowCommand::Start { sequence_id }) => {
                        assert_eq!(
                            sequence_id.get(),
                            1,
                            "expected START(1) targeting target's seq"
                        );
                    }
                    other => panic!("expected ControlFlow::Start, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    #[test]
    fn lower_fork_emits_start_shared() {
        let exrail = lower_launch_fork_send(vec![], |call_expr, _exprs| HirStmt::Fork {
            call: call_expr,
        });
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::ControlFlow(ControlFlowCommand::StartShared { sequence_id }) => {
                        assert_eq!(sequence_id.get(), 1, "expected START_SHARED(1)");
                    }
                    other => panic!("expected ControlFlow::StartShared, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    #[test]
    fn lower_send_explicit_addr_emits_sendloco() {
        let exrail = lower_launch_fork_send(vec![], |call_expr, exprs| {
            let loco_expr = exprs.insert(HirExpr {
                kind: HirExprKind::Const(Value::Int(42)),
                ty: Ty::Int,
                span: crate::shared::span::dummy_span(0..0),
            });
            HirStmt::Send {
                loco: loco_expr,
                call: call_expr,
            }
        });
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::ControlFlow(ControlFlowCommand::SendLoco {
                        loco_id,
                        sequence_id,
                    }) => {
                        assert_eq!(loco_id.get(), 42, "expected SENDLOCO(42, ...)");
                        assert_eq!(sequence_id.get(), 1, "expected SENDLOCO(42, 1)");
                    }
                    other => panic!("expected ControlFlow::SendLoco, got {:?}", other),
                }
            }
            other => panic!("expected Sequence, got {:?}", other),
        }
    }

    #[test]
    fn lower_error_on_unlowerable() {
        let mut store = DefStore::new();
        let mut exprs = IdVec::new();
        let lhs = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(1)),
            ty: Ty::Int,
            span: crate::shared::span::dummy_span(0..0),
        });
        let rhs = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(2)),
            ty: Ty::Int,
            span: crate::shared::span::dummy_span(0..0),
        });
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
            },
            ty: Ty::Int,
            span: crate::shared::span::dummy_span(10..20),
        });
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("bad_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        let mut proc_bodies = IdMap::new();
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: HirBlock {
                    exprs,
                    stmts: vec![HirStmt::Expr(root)],
                    terminator: HirTerminator::Unit,
                },
            },
        );
        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies: IdMap::new(),
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_err(), "expected error for unlowerable expression");
        let errors = result.err().unwrap();
        assert!(!errors.is_empty(), "expected at least 1 error");
        assert!(
            matches!(errors[0].kind, LowerErrorKind::UnlowerableExpression),
            "expected UnlowerableExpression, got {:?}",
            errors[0].kind
        );
    }

    #[test]
    fn lower_if_signal_is_red() {
        let mut store = DefStore::new();
        let signal_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Signal,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: vec![None],
        });
        // Init body: signal with red=1, amber=2, green=3
        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: signal_id,
                fields: vec![Value::Int(1), Value::Int(2), Value::Int(3)].into(),
            }),
            ty: Ty::Device(signal_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(signal_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id,
            InitBody {
                exprs: init_exprs,
                root: init_root,
            },
        );

        // Proc body: if signal.is_red() { }
        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: signal_id,
                fields: vec![Value::Int(1), Value::Int(2), Value::Int(3)].into(),
            }),
            ty: Ty::Device(signal_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let cond_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::SignalIsRed {
                device: device_expr,
            }),
            ty: Ty::Condition,
            span: crate::shared::span::dummy_span(0..0),
        });
        let then_block = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            }),
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        };
        let then_expr = body_exprs.insert(then_block);
        let if_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::If {
                cond: cond_expr,
                then: then_expr,
                else_: None,
            },
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(if_expr)],
            terminator: HirTerminator::Unit,
        };
        let mut proc_bodies = IdMap::new();
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );
        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok(), "lower_to_exrail failed: {:?}", result.err());
        let exrail = result.unwrap();
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::If { condition, .. } => match condition {
                        IfCondition::Red { signal_id } => assert_eq!(signal_id.get(), 1),
                        c => panic!("expected IfRed, got {:?}", c),
                    },
                    s => panic!("expected If, got {:?}", s),
                }
            }
            i => panic!("expected Sequence, got {:?}", i),
        }
    }

    #[test]
    fn lower_if_turnout_is_closed() {
        let mut store = DefStore::new();
        let turnout_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: vec![],
        });
        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: turnout_id,
                fields: vec![Value::Int(1)].into(),
            }),
            ty: Ty::Device(turnout_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(turnout_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id,
            InitBody {
                exprs: init_exprs,
                root: init_root,
            },
        );

        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: turnout_id,
                fields: vec![Value::Int(1)].into(),
            }),
            ty: Ty::Device(turnout_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let cond_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::TurnoutIsClosed {
                device: device_expr,
            }),
            ty: Ty::Condition,
            span: crate::shared::span::dummy_span(0..0),
        });
        let then_block = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            }),
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        };
        let then_expr = body_exprs.insert(then_block);
        let if_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::If {
                cond: cond_expr,
                then: then_expr,
                else_: None,
            },
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(if_expr)],
            terminator: HirTerminator::Unit,
        };
        let mut proc_bodies = IdMap::new();
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );
        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok());
        let exrail = result.unwrap();
        match &exrail.items[1] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::If { condition, .. } => match condition {
                        IfCondition::Closed { turnout_id } => assert_eq!(turnout_id.get(), 1),
                        c => panic!("expected IfClosed, got {:?}", c),
                    },
                    s => panic!("expected If, got {:?}", s),
                }
            }
            i => panic!("expected Sequence, got {:?}", i),
        }
    }

    #[test]
    fn lower_if_sensor_is_active() {
        let mut store = DefStore::new();
        let sensor_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Sensor,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: vec![],
        });
        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: sensor_id,
                fields: vec![Value::Int(5)].into(),
            }),
            ty: Ty::Device(sensor_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(sensor_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(
            bind_id,
            InitBody {
                exprs: init_exprs,
                root: init_root,
            },
        );

        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: sensor_id,
                fields: vec![Value::Int(5)].into(),
            }),
            ty: Ty::Device(sensor_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let cond_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::SensorIsActive {
                device: device_expr,
            }),
            ty: Ty::Condition,
            span: crate::shared::span::dummy_span(0..0),
        });
        let then_block = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            }),
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        };
        let then_expr = body_exprs.insert(then_block);
        let if_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::If {
                cond: cond_expr,
                then: then_expr,
                else_: None,
            },
            ty: Ty::Unit,
            span: crate::shared::span::dummy_span(0..0),
        });
        let proc_body = HirBlock {
            exprs: body_exprs,
            stmts: vec![HirStmt::Expr(if_expr)],
            terminator: HirTerminator::Unit,
        };
        let mut proc_bodies = IdMap::new();
        let proc_id = store.insert_proc(ProcDef {
            kind: ProcKind::Proc,
            name: crate::shared::interner::intern("test_proc"),
            params: SmolVec::new(),
            param_ids: SmolVec::new(),
            ret: Some(Ty::Unit),
        });
        proc_bodies.insert(
            proc_id,
            HirProc {
                kind: ProcKind::Proc,
                params: SmolVec::new(),
                body: proc_body,
            },
        );
        let program = HirProgram {
            store,
            proc_bodies,
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok());
        let exrail = result.unwrap();
        match &exrail.items[0] {
            ExrailItem::Sequence(ExrailSequence::Sequence { block, .. }) => {
                assert_eq!(block.stmts.len(), 1);
                match &block.stmts[0] {
                    ExrailStmt::If { condition, .. } => match condition {
                        IfCondition::Active { vpin } => assert_eq!(vpin.get(), 5),
                        c => panic!("expected IfActive, got {:?}", c),
                    },
                    s => panic!("expected If, got {:?}", s),
                }
            }
            i => panic!("expected Sequence, got {:?}", i),
        }
    }

    #[test]
    fn lower_empty_program() {
        let store = DefStore::new();
        let program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies: IdMap::new(),
            event_handlers: Vec::new(),
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok(), "lower_to_exrail failed: {:?}", result.err());
        let exrail = result.unwrap();
        assert!(exrail.items.is_empty(), "expected empty program");
    }
}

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
//! - `expr` — Expression, statement, block, and intrinsic-call lowering
//! - `sequence` — Procedure/route/automation and startup sequence lowering

pub mod ctx;
pub mod device;
pub mod expr;
pub mod sequence;

// ── Re-exports ───────────────────────────────────────────────

pub use ctx::LowerCtx;
pub use device::*;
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

        // Pass 0: Device definitions from init bodies
        let mut items = ctx.lower_init_bodies();

        // Pass 1: Procedure sequences
        items.extend(ctx.lower_all_procs());

        // Pass 1b: Startup block as SEQUENCE(0)
        if let Some(startup) = ctx.lower_startup() {
            items.push(startup);
        }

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
    use crate::semantic::check::store::DefStore;
    use crate::error::LowerErrorKind;
    use crate::semantic::ir::ty::{BindDef, DeviceDef, DeviceKind, ProcDef, ProcKind, Ty};
    use crate::semantic::ir::program::{
        HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt, HirTerminator,
    };
    use crate::core::id_map::IdMap;
    use crate::semantic::ir::value::{InitBody, IntrinsicCall, Value};
    use crate::core::id_vec::IdVec;
    use smolvec::SmolVec;
    use crate::parser::ast::BinaryOp;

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
            span: (0..0).into(),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
        };

        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };

        let result = program.lower_to_exrail(&allocation);
        assert!(
            result.is_ok(),
            "lower_to_exrail failed: {:?}",
            result.err()
        );
        let exrail = result.unwrap();
        assert_eq!(exrail.items.len(), 1, "expected 1 item");
        match &exrail.items[0] {
            ExrailItem::Definition(ExrailDefinition::PinTurnout {
                id, vpin, ..
            }) => {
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
            span: (0..0).into(),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
        };

        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };

        let result = program.lower_to_exrail(&allocation);
        assert!(
            result.is_ok(),
            "lower_to_exrail failed: {:?}",
            result.err()
        );
        let exrail = result.unwrap();
        assert_eq!(exrail.items.len(), 1, "expected 1 item");
        match &exrail.items[0] {
            ExrailItem::Definition(ExrailDefinition::Roster {
                id, address, name,
            }) => {
                assert_eq!(id.get(), 3, "expected LocoId 3 from DCC address");
                assert_eq!(*address, 3, "expected address 3");
                assert_eq!(
                    name.as_deref(),
                    Some("loco_3"),
                    "expected default name"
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
            span: (0..0).into(),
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
            span: (0..0).into(),
        });
        let throw_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::TurnoutThrow {
                device: device_expr,
            }),
            ty: Ty::Unit,
            span: (0..0).into(),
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
        };

        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(
            result.is_ok(),
            "lower_to_exrail failed: {:?}",
            result.err()
        );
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

    #[test]
    fn lower_error_on_unlowerable() {
        let mut store = DefStore::new();
        let mut exprs = IdVec::new();
        let lhs = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(1)),
            ty: Ty::Int,
            span: (0..0).into(),
        });
        let rhs = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(2)),
            ty: Ty::Int,
            span: (0..0).into(),
        });
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::Binary {
                op: BinaryOp::Add,
                lhs,
                rhs,
            },
            ty: Ty::Int,
            span: (10..20).into(),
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
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(
            result.is_err(),
            "expected error for unlowerable expression"
        );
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
        // Init body: signal with vpin=1
        let mut init_exprs = IdVec::new();
        let init_root = init_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: signal_id,
                fields: vec![Value::Int(1)].into(),
            }),
            ty: Ty::Device(signal_id),
            span: (0..0).into(),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(signal_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs: init_exprs, root: init_root });

        // Proc body: if signal.is_red() { }
        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: signal_id,
                fields: vec![Value::Int(1)].into(),
            }),
            ty: Ty::Device(signal_id),
            span: (0..0).into(),
        });
        let cond_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::SignalIsRed { device: device_expr }),
            ty: Ty::Condition,
            span: (0..0).into(),
        });
        let then_block = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            }),
            ty: Ty::Unit,
            span: (0..0).into(),
        };
        let then_expr = body_exprs.insert(then_block);
        let if_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::If { cond: cond_expr, then: then_expr, else_: None },
            ty: Ty::Unit,
            span: (0..0).into(),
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
        proc_bodies.insert(proc_id, HirProc { kind: ProcKind::Proc, params: SmolVec::new(), body: proc_body });
        let program = HirProgram { store, proc_bodies, startup_proc: None, init_bodies };
        let allocation = AllocationResult { boards: vec![], errors: vec![], next_free_vpin: 0, pins: vec![] };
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
            span: (0..0).into(),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(turnout_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs: init_exprs, root: init_root });

        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: turnout_id,
                fields: vec![Value::Int(1)].into(),
            }),
            ty: Ty::Device(turnout_id),
            span: (0..0).into(),
        });
        let cond_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::TurnoutIsClosed { device: device_expr }),
            ty: Ty::Condition,
            span: (0..0).into(),
        });
        let then_block = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            }),
            ty: Ty::Unit,
            span: (0..0).into(),
        };
        let then_expr = body_exprs.insert(then_block);
        let if_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::If { cond: cond_expr, then: then_expr, else_: None },
            ty: Ty::Unit,
            span: (0..0).into(),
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
        proc_bodies.insert(proc_id, HirProc { kind: ProcKind::Proc, params: SmolVec::new(), body: proc_body });
        let program = HirProgram { store, proc_bodies, startup_proc: None, init_bodies };
        let allocation = AllocationResult { boards: vec![], errors: vec![], next_free_vpin: 0, pins: vec![] };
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
            span: (0..0).into(),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(sensor_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs: init_exprs, root: init_root });

        let mut body_exprs = IdVec::new();
        let device_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: sensor_id,
                fields: vec![Value::Int(5)].into(),
            }),
            ty: Ty::Device(sensor_id),
            span: (0..0).into(),
        });
        let cond_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::IntrinsicCall(IntrinsicCall::SensorIsActive { device: device_expr }),
            ty: Ty::Condition,
            span: (0..0).into(),
        });
        let then_block = HirExpr {
            kind: HirExprKind::Block(HirBlock {
                exprs: IdVec::new(),
                stmts: vec![],
                terminator: HirTerminator::Unit,
            }),
            ty: Ty::Unit,
            span: (0..0).into(),
        };
        let then_expr = body_exprs.insert(then_block);
        let if_expr = body_exprs.insert(HirExpr {
            kind: HirExprKind::If { cond: cond_expr, then: then_expr, else_: None },
            ty: Ty::Unit,
            span: (0..0).into(),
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
        proc_bodies.insert(proc_id, HirProc { kind: ProcKind::Proc, params: SmolVec::new(), body: proc_body });
        let program = HirProgram { store, proc_bodies, startup_proc: None, init_bodies };
        let allocation = AllocationResult { boards: vec![], errors: vec![], next_free_vpin: 0, pins: vec![] };
        let result = program.lower_to_exrail(&allocation);
        assert!(result.is_ok());
        let exrail = result.unwrap();
        match &exrail.items[1] {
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
        };
        let allocation = AllocationResult {
            boards: vec![],
            errors: vec![],
            next_free_vpin: 0,
            pins: vec![],
        };
        let result = program.lower_to_exrail(&allocation);
        assert!(
            result.is_ok(),
            "lower_to_exrail failed: {:?}",
            result.err()
        );
        let exrail = result.unwrap();
        assert!(exrail.items.is_empty(), "expected empty program");
    }
}

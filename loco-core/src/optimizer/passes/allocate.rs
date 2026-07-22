//! HW allocation pass — assigns VPINs from hardware config to device MakeComposite nodes.
//!
//! This pass MUST run before all other optimization passes so that VPIN constants
//! are available for const folding, specialization, inlining, and DCE.

use crate::codegen::hw::PinKind;
use crate::codegen::hw::allocator::{AllocateResult, AllocatedBoard, PinAllocation};
use crate::codegen::hw::config::HardwareConfig;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::check::store::DefStore;
use crate::semantic::ir::program::{
    HirBlock, HirExpr, HirExprKind, HirProgram, HirStmt, HirTerminator,
};
use crate::semantic::ir::ty::{DeviceKind, Ty};
use crate::semantic::ir::value::Value;

/// Run the HW allocation pass.
///
/// Must run BEFORE all other optimization passes so that VPIN constants
/// are available for folding, specialization, inlining, and DCE.
///
/// Returns an `AllocateResult` with boards, pin allocations, and errors.
/// If `errors` is non-empty, the caller should treat this as a compilation failure
/// (per D-02: hard error on allocation failure).
pub fn apply(program: &mut HirProgram, config: &HardwareConfig) -> AllocateResult {
    // Phase 1: allocate board VPIN ranges
    let board_result = crate::codegen::hw::allocator::allocate(config);
    let mut cursors = vec![0u8; board_result.boards.len()];
    let mut pins = Vec::new();
    let mut lower_errors: Vec<LowerError> = Vec::new();

    // Phase 2: walk all init bodies, find MakeComposite(Device(...))
    for body in program.init_bodies.values_mut() {
        walk_init_body(
            &mut body.exprs,
            body.root,
            &board_result.boards,
            &mut cursors,
            &mut pins,
            &mut lower_errors,
            &program.store,
        );
    }

    // Convert LowerErrors to display strings for the public API
    let mut errors: Vec<String> = board_result.errors;
    errors.extend(lower_errors.iter().map(|e| format!("{e:?}")));

    AllocateResult {
        boards: board_result.boards,
        pins,
        errors,
        next_free_vpin: board_result.next_free_vpin,
    }
}

/// Recursively walk an init body expression tree, replacing device MakeComposite
/// pin arguments with concrete VPIN constants.
fn walk_init_body(
    exprs: &mut IdVec<HirExpr>,
    id: Id<HirExpr>,
    boards: &[AllocatedBoard],
    cursors: &mut Vec<u8>,
    pins: &mut Vec<PinAllocation>,
    errors: &mut Vec<LowerError>,
    store: &DefStore,
) {
    // Visit children first (bottom-up)
    exprs.for_children_mut(id, |exprs, child_id| {
        walk_init_body(exprs, child_id, boards, cursors, pins, errors, store);
    });

    // `for_children_mut` doesn't recurse into `HirExprKind::Block` by
    // design — every other `for_children_mut` call site (const_fold,
    // specialize) handles nested blocks explicitly right next to its own
    // call; this one didn't. Nothing in the current grammar produces a
    // `Block` inside an `InitBody` tree yet, so this is a consistency fix
    // rather than a fix for an observed crash.
    if let HirExprKind::Block(block) = &mut exprs[id].kind {
        walk_init_block(block, boards, cursors, pins, errors, store);
    }

    // Check if this is a device MakeComposite
    if let HirExprKind::MakeComposite {
        ty: Ty::Device(def_id),
        ref args,
    } = exprs[id].kind.clone()
    {
        let def = store.device(def_id);
        let mut new_args: Vec<Id<HirExpr>> = args.to_vec();

        for (i, req) in def.pin_requirements.iter().enumerate() {
            if let Some(pin_kind) = req {
                // Find a board with matching pin kind and a free pin
                if let Some((board_idx, pin)) = find_free_pin(boards, cursors, *pin_kind) {
                    let vpin = boards[board_idx]
                        .vpin_offset
                        .checked_add(pin as u16)
                        .expect("VPIN overflow");
                    cursors[board_idx] += 1;

                    // Create new expression with assigned VPIN
                    let new_id = exprs.allocate();
                    exprs.assign(
                        &new_id,
                        HirExpr {
                            kind: HirExprKind::Const(Value::Int(vpin as i64)),
                            ty: Ty::Pin,
                            span: exprs[id].span,
                        },
                    );

                    // Replace the arg at position i
                    new_args[i] = new_id;

                    pins.push(PinAllocation {
                        board_index: board_idx,
                        pin,
                        vpin,
                        device: def.kind,
                        path: vec![
                            match def.kind {
                                DeviceKind::Turnout => "turnout",
                                DeviceKind::PinTurnout => "turnout_pin",
                                DeviceKind::DccTurnout => "turnout_dcc",
                                DeviceKind::ServoTurnout => "turnout_servo",
                                DeviceKind::VirtualTurnout => "turnout_virtual",
                                DeviceKind::Signal => "signal",
                                DeviceKind::DccSignal => "signal_dcc",
                                DeviceKind::ServoSignal => "signal_servo",
                                DeviceKind::Sensor => "sensor",
                                DeviceKind::Loco => "loco",
                                DeviceKind::ImplicitLoco => "implicit_loco",
                                DeviceKind::Roster => "roster",
                                DeviceKind::GenericPin => "pin",
                            }
                            .into(),
                        ],
                        span: exprs[id].span,
                    });
                } else {
                    // D-02: Hard error — no compatible board with free pins
                    let device_name = match def.kind {
                        DeviceKind::Turnout => "Turnout",
                        DeviceKind::PinTurnout => "PinTurnout",
                        DeviceKind::DccTurnout => "DccTurnout",
                        DeviceKind::ServoTurnout => "ServoTurnout",
                        DeviceKind::VirtualTurnout => "VirtualTurnout",
                        DeviceKind::Signal => "Signal",
                        DeviceKind::DccSignal => "DccSignal",
                        DeviceKind::ServoSignal => "ServoSignal",
                        DeviceKind::Sensor => "Sensor",
                        DeviceKind::Loco => "Loco",
                        DeviceKind::ImplicitLoco => "ImplicitLoco",
                        DeviceKind::Roster => "Roster",
                        DeviceKind::GenericPin => "GenericPin",
                    };
                    let pin_kind_name = match pin_kind {
                        PinKind::DigitalIn => "DigitalIn",
                        PinKind::DigitalOut => "DigitalOut",
                        PinKind::PWM => "PWM",
                        PinKind::AnalogIn => "AnalogIn",
                        PinKind::AnalogOut => "AnalogOut",
                    };
                    errors.push(LowerError::new(
                        LowerErrorKind::AllocationFailed {
                            message: format!(
                                "Cannot allocate {} pin for device {}: no board with compatible {} pins available",
                                pin_kind_name, device_name, pin_kind_name,
                            ),
                        },
                        crate::shared::span::dummy_span(0..0),
                    ));
                }
            }
        }

        // Update the MakeComposite args if any were replaced
        exprs[id].kind = HirExprKind::MakeComposite {
            ty: Ty::Device(def_id),
            args: new_args.into(),
        };
    }
}

/// Recurses `walk_init_body` into a nested block's statements and tail
/// expression — see the call site's comment in `walk_init_body` above.
fn walk_init_block(
    block: &mut HirBlock,
    boards: &[AllocatedBoard],
    cursors: &mut Vec<u8>,
    pins: &mut Vec<PinAllocation>,
    errors: &mut Vec<LowerError>,
    store: &DefStore,
) {
    for stmt in &mut block.stmts {
        match stmt {
            HirStmt::Expr(id)
            | HirStmt::Binding { value: id, .. }
            | HirStmt::Launch { call: id }
            | HirStmt::Fork { call: id } => {
                walk_init_body(&mut block.exprs, *id, boards, cursors, pins, errors, store);
            }
            HirStmt::Block(inner) => walk_init_block(inner, boards, cursors, pins, errors, store),
            HirStmt::Send { loco, call } => {
                walk_init_body(
                    &mut block.exprs,
                    *loco,
                    boards,
                    cursors,
                    pins,
                    errors,
                    store,
                );
                walk_init_body(
                    &mut block.exprs,
                    *call,
                    boards,
                    cursors,
                    pins,
                    errors,
                    store,
                );
            }
        }
    }
    if let HirTerminator::Expr(id) = block.terminator {
        walk_init_body(&mut block.exprs, id, boards, cursors, pins, errors, store);
    }
}

/// Find the first board with a compatible pin kind that has remaining free pins.
fn find_free_pin(
    boards: &[AllocatedBoard],
    cursors: &[u8],
    pin_kind: PinKind,
) -> Option<(usize, u8)> {
    boards.iter().enumerate().find_map(|(idx, board)| {
        if cursors[idx] < board.pins.count && board.pins.kind.contains(&pin_kind) {
            Some((idx, cursors[idx]))
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use smolvec::SmolVec;

    use crate::codegen::hw::config::{
        AddressRange, BoardInstance, BoardType, HalDriver, PinCapabilities,
    };
    use crate::core::id_map::IdMap;
    use crate::semantic::check::store::DefStore;
    use crate::semantic::ir::program::{HirExpr, HirProgram};
    use crate::semantic::ir::ty::{BindDef, DeviceDef, DeviceKind, Ty};
    use crate::semantic::ir::value::InitBody;

    fn make_device_def(kind: DeviceKind, pin_kind: Option<PinKind>) -> DeviceDef {
        DeviceDef {
            kind,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
            pin_requirements: vec![pin_kind],
        }
    }

    fn make_hir_program(
        device_id: Id<DeviceDef>,
        mut store: DefStore,
    ) -> (HirProgram, Id<BindDef>) {
        let mut exprs = IdVec::new();
        let arg_id = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::UnallocatedPin),
            ty: Ty::Pin,
            span: crate::shared::span::dummy_span(0..0),
        });
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::MakeComposite {
                ty: Ty::Device(device_id),
                args: vec![arg_id].into(),
            },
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
        (program, bind_id)
    }

    #[test]
    fn allocate_happy_path() {
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "MCP23017_16io".into(),
                description: None,
                driver: HalDriver::Mcp23017,
                address_range: AddressRange {
                    start: 0x20,
                    end: 0x27,
                },
                pins: PinCapabilities {
                    kind: vec![PinKind::DigitalOut],
                    count: 8,
                },
            }],
            instance: vec![BoardInstance {
                type_name: "MCP23017_16io".into(),
                count: 1,
                address: None,
            }],
            vpin_floor: 0,
        };

        let mut store = DefStore::new();
        let device_id = store.insert_device(make_device_def(
            DeviceKind::PinTurnout,
            Some(PinKind::DigitalOut),
        ));
        let (mut program, bind_id) = make_hir_program(device_id, store);

        let result = apply(&mut program, &config);
        assert!(result.errors.is_empty(), "Errors: {:?}", result.errors);
        assert_eq!(result.pins.len(), 1, "Expected 1 pin allocation");

        let body = program.init_bodies.get(bind_id).unwrap();
        let root_expr = &body.exprs[body.root];
        if let HirExprKind::MakeComposite { ref args, .. } = root_expr.kind {
            assert_eq!(args.len(), 1, "MakeComposite should have 1 arg");
            let arg = &body.exprs[args[0]];
            match &arg.kind {
                HirExprKind::Const(Value::Int(vpin)) => {
                    assert_eq!(*vpin, 0, "Expected VPIN 0");
                }
                other => panic!("Expected Const(Int) arg, got {:?}", other),
            }
        } else {
            panic!("Root expr should be MakeComposite");
        }
    }

    /// §4.4 regression: a device `MakeComposite` reachable only through a
    /// nested `Block`'s tail expression must still get its pin allocated —
    /// `for_children_mut` doesn't recurse into `Block` by design, so
    /// `walk_init_body` needs its own explicit handling (mirroring the
    /// other `for_children_mut` callers) rather than relying on it.
    #[test]
    fn allocate_finds_device_nested_in_block_tail() {
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "MCP23017_16io".into(),
                description: None,
                driver: HalDriver::Mcp23017,
                address_range: AddressRange {
                    start: 0x20,
                    end: 0x27,
                },
                pins: PinCapabilities {
                    kind: vec![PinKind::DigitalOut],
                    count: 8,
                },
            }],
            instance: vec![BoardInstance {
                type_name: "MCP23017_16io".into(),
                count: 1,
                address: None,
            }],
            vpin_floor: 0,
        };

        let mut store = DefStore::new();
        let device_id = store.insert_device(make_device_def(
            DeviceKind::PinTurnout,
            Some(PinKind::DigitalOut),
        ));

        let mut block_exprs = IdVec::new();
        let arg_id = block_exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::UnallocatedPin),
            ty: Ty::Pin,
            span: crate::shared::span::dummy_span(0..0),
        });
        let make_composite_id = block_exprs.insert(HirExpr {
            kind: HirExprKind::MakeComposite {
                ty: Ty::Device(device_id),
                args: vec![arg_id].into(),
            },
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let inner_block = HirBlock {
            exprs: block_exprs,
            stmts: vec![],
            terminator: HirTerminator::Expr(make_composite_id),
        };

        let mut exprs = IdVec::new();
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::Block(inner_block),
            ty: Ty::Device(device_id),
            span: crate::shared::span::dummy_span(0..0),
        });
        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let mut program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
            event_handlers: Vec::new(),
        };

        let result = apply(&mut program, &config);
        assert!(result.errors.is_empty(), "Errors: {:?}", result.errors);
        assert_eq!(
            result.pins.len(),
            1,
            "Expected 1 pin allocation to reach the nested device"
        );

        let body = program.init_bodies.get(bind_id).unwrap();
        let HirExprKind::Block(ref inner) = body.exprs[body.root].kind else {
            panic!("root should still be a Block");
        };
        let HirTerminator::Expr(tail_id) = inner.terminator else {
            panic!("expected Expr terminator");
        };
        let HirExprKind::MakeComposite { ref args, .. } = inner.exprs[tail_id].kind else {
            panic!("expected MakeComposite in block tail");
        };
        match &inner.exprs[args[0]].kind {
            HirExprKind::Const(Value::Int(vpin)) => assert_eq!(*vpin, 0),
            other => {
                panic!("expected allocated VPIN, got {other:?} — nested device was never visited")
            }
        }
    }

    #[test]
    fn allocate_insufficient_pins() {
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "DigitalInBoard".into(),
                description: None,
                driver: HalDriver::Mcp23017,
                address_range: AddressRange {
                    start: 0x20,
                    end: 0x20,
                },
                pins: PinCapabilities {
                    kind: vec![PinKind::DigitalIn],
                    count: 8,
                },
            }],
            instance: vec![BoardInstance {
                type_name: "DigitalInBoard".into(),
                count: 1,
                address: None,
            }],
            vpin_floor: 0,
        };

        let mut store = DefStore::new();
        let device_id = store.insert_device(make_device_def(
            DeviceKind::PinTurnout,
            Some(PinKind::DigitalOut),
        ));
        let (mut program, _) = make_hir_program(device_id, store);

        let result = apply(&mut program, &config);
        assert!(!result.errors.is_empty(), "Expected allocation errors");
        assert!(result.pins.is_empty(), "Expected no pin allocations");
    }
}

//! HW allocation pass — assigns VPINs from hardware config to device MakeComposite nodes.
//!
//! This pass MUST run before all other optimization passes so that VPIN constants
//! are available for const folding, specialization, inlining, and DCE.

use crate::recode::error::{LowerError, LowerErrorKind};
use crate::recode::hir::{HirExpr, HirExprKind, HirProgram, Value};
use crate::recode::hw::allocator::{AllocateResult, PinAllocation};
use crate::recode::hw::config::HardwareConfig;
use crate::recode::hw::allocator::AllocatedBoard;
use crate::recode::id_vec::{Id, IdVec};
use crate::recode::store::DefStore;
use crate::recode::ty::{DeviceKind, PinKind, Ty};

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
    let board_result = crate::recode::hw::allocator::allocate(config);
    let mut cursors = vec![0u8; board_result.boards.len()];
    let mut pins = Vec::new();
    let mut errors = board_result.errors;

    // Phase 2: walk all init bodies, find MakeComposite(Device(...))
    for body in program.init_bodies.values_mut() {
        walk_init_body(
            &mut body.exprs,
            body.root,
            &board_result.boards,
            &mut cursors,
            &mut pins,
            &mut errors,
            &program.store,
        );
    }

    AllocateResult {
        boards: board_result.boards,
        pins,
        errors,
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
                            ty: Ty::Int,
                            span: (0..0).into(),
                        },
                    );

                    // Replace the arg at position i
                    new_args[i] = new_id;

                    pins.push(PinAllocation {
                        board_index: board_idx,
                        pin,
                        vpin,
                        device: def.kind,
                        path: vec![],
                        span: (0..0).into(),
                    });
                } else {
                    // D-02: Hard error — no compatible board with free pins
                    let device_name = match def.kind {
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
                        (0..0).into(),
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

    use crate::recode::hw::config::{AddressRange, BoardInstance, BoardType, PinCapabilities};
    use crate::recode::hir::{HirExpr, HirProgram, IdMap, InitBody};
    use crate::recode::store::DefStore;
    use crate::recode::ty::{BindDef, DeviceDef, DeviceKind, PinKind, Ty};

    #[test]
    fn allocate_happy_path() {
        // 1. HardwareConfig with one board offering DigitalOut pins
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "MCP23017_16io".into(),
                description: None,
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
        };

        // 2. HirProgram with a Turnout device MakeComposite
        let mut store = DefStore::new();
        let pr: SmolVec<Option<PinKind>> = vec![Some(PinKind::DigitalOut)].into_iter().collect();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::PinTurnout,
            fields: SmolVec::new(),
            param_ids: SmolVec::new(),
            pin_requirements: pr,
            methods: SmolVec::new(),
        });

        // Build expression tree:
        //   MakeComposite(Device(turnout), [Const(Int(0))])
        // arg0 is a dummy sentinel that should be replaced by the allocator
        let mut exprs = IdVec::new();
        let arg_id = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(0)),
            ty: Ty::Int,
            span: (0..0).into(),
        });
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::MakeComposite {
                ty: Ty::Device(device_id),
                args: vec![arg_id].into(),
            },
            ty: Ty::Device(device_id),
            span: (0..0).into(),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let mut program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
        };

        // 3. Run allocation
        let result = apply(&mut program, &config);

        // 4. Verify allocation result
        assert!(result.errors.is_empty(), "Errors: {:?}", result.errors);
        assert_eq!(result.pins.len(), 1, "Expected 1 pin allocation");
        // vpin is u16, always non-negative

        // 5. Verify the MakeComposite arg at position 0 was replaced with a Const Int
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

    #[test]
    fn allocate_insufficient_pins() {
        // 1. HardwareConfig with a board that has DigitalIn pins (not DigitalOut)
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "DigitalInBoard".into(),
                description: None,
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
        };

        // 2. HirProgram with a Turnout needing DigitalOut
        let mut store = DefStore::new();
        let pr: SmolVec<Option<PinKind>> = vec![Some(PinKind::DigitalOut)].into_iter().collect();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::PinTurnout,
            fields: SmolVec::new(),
            param_ids: SmolVec::new(),
            pin_requirements: pr,
            methods: SmolVec::new(),
        });

        let mut exprs = IdVec::new();
        let arg_id = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(0)),
            ty: Ty::Int,
            span: (0..0).into(),
        });
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::MakeComposite {
                ty: Ty::Device(device_id),
                args: vec![arg_id].into(),
            },
            ty: Ty::Device(device_id),
            span: (0..0).into(),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let mut program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
        };

        // 3. Run allocation
        let result = apply(&mut program, &config);

        // 4. Verify errors
        assert!(!result.errors.is_empty(), "Expected allocation errors");
        assert!(
            matches!(result.errors[0].kind, LowerErrorKind::AllocationFailed { .. }),
            "Error should be AllocationFailed, got: {:?}",
            result.errors[0].kind
        );

        // 5. Verify no pin allocation was created
        assert!(result.pins.is_empty(), "Expected no pin allocations");
    }

    #[test]
    fn wiring_report_output() {
        // 1. Successful allocation setup (same as happy path)
        let config = HardwareConfig {
            board: vec![BoardType {
                name: "MCP23017_16io".into(),
                description: None,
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
        };

        let mut store = DefStore::new();
        let pr: SmolVec<Option<PinKind>> = vec![Some(PinKind::DigitalOut)].into_iter().collect();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::PinTurnout,
            fields: SmolVec::new(),
            param_ids: SmolVec::new(),
            pin_requirements: pr,
            methods: SmolVec::new(),
        });

        let mut exprs = IdVec::new();
        let arg_id = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Int(0)),
            ty: Ty::Int,
            span: (0..0).into(),
        });
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::MakeComposite {
                ty: Ty::Device(device_id),
                args: vec![arg_id].into(),
            },
            ty: Ty::Device(device_id),
            span: (0..0).into(),
        });

        let bind_id = store.insert_bind(BindDef(Ty::Device(device_id)));
        let mut init_bodies = IdMap::new();
        init_bodies.insert(bind_id, InitBody { exprs, root });

        let mut program = HirProgram {
            store,
            proc_bodies: IdMap::new(),
            startup_proc: None,
            init_bodies,
        };

        let result = apply(&mut program, &config);
        assert!(result.errors.is_empty(), "Errors: {:?}", result.errors);

        // 2. Generate wiring report
        let report = result.wiring_report();

        // 3. Verify report content
        assert!(
            report.contains("WIRING REPORT"),
            "Report should contain 'WIRING REPORT'"
        );
        assert!(report.contains("Board:"), "Report should contain 'Board:'");
        assert!(
            report.contains("VPIN offset:"),
            "Report should contain 'VPIN offset:'"
        );
        assert!(
            report.contains("MCP23017_16io"),
            "Report should contain the board type name"
        );
    }
}

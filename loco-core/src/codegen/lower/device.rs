//! Device lowering — converts init body expressions to EXRAIL definitions.
use crate::shared::span::Span as SimpleSpan;

use crate::codegen::ir::*;
use crate::codegen::types::*;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::ir::program::HirExprKind;
use crate::semantic::ir::ty::DeviceKind;
use crate::semantic::ir::value::Value;
use crate::shared::interner;

use super::ctx::LowerCtx;

impl<'a> LowerCtx<'a> {
    /// Walk all init bodies after optimization and extract ExrailDefinitions.
    ///
    /// Each init body root should be `Const(Value::Device{def, fields})` after
    /// const_fold. Non-device composites are skipped. Non-const roots produce
    /// an `UnloweredDevice` error.
    pub fn lower_init_bodies(&mut self) -> Vec<ExrailItem> {
        let mut definitions = Vec::new();
        let bind_ids: Vec<_> = self.program.init_bodies.keys().collect();
        for bind_id in bind_ids {
            let Some(body) = self.program.init_bodies.get(bind_id) else {
                continue;
            };
            let root = &body.exprs[body.root];
            let HirExprKind::Const(Value::Device { def, fields }) = &root.kind else {
                self.errors
                    .push(LowerError::new(LowerErrorKind::UnloweredDevice, root.span));
                continue;
            };
            let dev = self.program.store.device(*def);
            // Sensors are addressed by VPIN directly — EXRAIL has no SENSOR
            // definition macro. Populate maps but emit no definition.
            if dev.kind == DeviceKind::Sensor {
                let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                // A device's own identity pin is always non-negative
                // (allocator-assigned) — negative VPINs (inverted read)
                // are only meaningful as an intrinsic argument, not here.
                let id = SensorId::new_checked(u16::try_from(vpin.get()).unwrap_or_else(|_| {
                    self.errors
                        .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                    0
                }));
                self.sensor_map.insert(*def, id);
                self.bind_sensor_map.insert(bind_id, id);
                continue;
            }
            let item = match dev.kind {
                DeviceKind::PinTurnout => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::PinTurnout {
                        id,
                        vpin,
                        description: None,
                    })
                }
                DeviceKind::DccTurnout => {
                    let addr = extract_dcc_addr(&fields[0], &mut self.errors, root.span);
                    let subaddr = extract_dcc_subaddr(&fields[1], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Turnout {
                        id,
                        addr,
                        subaddr,
                        description: None,
                    })
                }
                DeviceKind::ServoTurnout => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let active = extract_angle(&fields[1], &mut self.errors, root.span);
                    let inactive = extract_angle(&fields[2], &mut self.errors, root.span);
                    let profile = parse_profile(&fields[3], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::ServoTurnout {
                        id,
                        vpin,
                        active,
                        inactive,
                        profile,
                        description: None,
                    })
                }
                DeviceKind::VirtualTurnout => {
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::VirtualTurnout {
                        id,
                        description: None,
                    })
                }
                DeviceKind::Turnout => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::PinTurnout {
                        id,
                        vpin,
                        description: None,
                    })
                }
                DeviceKind::DccSignal => {
                    let addr = extract_dcc_addr(&fields[0], &mut self.errors, root.span);
                    let subaddr = extract_dcc_subaddr(&fields[1], &mut self.errors, root.span);
                    let id = match self.alloc_signal_id() {
                        Some(id) => id,
                        None => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            continue;
                        }
                    };
                    self.signal_map.insert(*def, id);
                    self.bind_signal_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::DccSignal { id, addr, subaddr })
                }
                DeviceKind::ServoSignal => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let red = extract_angle(&fields[1], &mut self.errors, root.span);
                    let amber = extract_angle(&fields[2], &mut self.errors, root.span);
                    let green = extract_angle(&fields[3], &mut self.errors, root.span);
                    // Pin-based servo signals use VPIN as the identifier.
                    let id =
                        SignalId::new_checked(u16::try_from(vpin.get()).unwrap_or_else(|_| {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            0
                        }));
                    self.signal_map.insert(*def, id);
                    self.bind_signal_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::ServoSignal {
                        id,
                        vpin,
                        red,
                        amber,
                        green,
                    })
                }
                DeviceKind::Signal => {
                    let red = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let amber = extract_vpin(&fields[1], &mut self.errors, root.span);
                    let green = extract_vpin(&fields[2], &mut self.errors, root.span);
                    // Pin-based signals use the red VPIN as the identifier
                    // in EXRAIL commands (IFRED/IFAMBER/etc. address the
                    // signal by its red pin per SPEC.md).
                    let id = SignalId::new_checked(u16::try_from(red.get()).unwrap_or_else(|_| {
                        self.errors
                            .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                        0
                    }));
                    self.signal_map.insert(*def, id);
                    self.bind_signal_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Signal {
                        id,
                        red,
                        amber,
                        green,
                    })
                }
                DeviceKind::Sensor => {
                    continue; // handled above
                }
                DeviceKind::GenericPin => {
                    // A raw pin has no EXRAIL definition macro at all —
                    // `SET`/`RESET`/`BLINK`/`FADE`/`SERVO`/`LATCH`/`UNLATCH`
                    // reference the VPIN directly (read straight off the
                    // device's own field value by `read_vpin`, not via an
                    // identity map like turnouts/signals/sensors use), so
                    // there's nothing to emit or track here.
                    continue;
                }
                DeviceKind::Loco => {
                    let addr_val = match &fields[0] {
                        Value::Int(n) => *n,
                        _ => {
                            self.errors
                                .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                            0
                        }
                    };
                    let id = match u16::try_from(addr_val).ok().and_then(LocoId::new) {
                        Some(id) => id,
                        None => match self.alloc_loco_id() {
                            Some(id) => id,
                            None => {
                                self.errors
                                    .push(LowerError::new(LowerErrorKind::FieldError, root.span));
                                continue;
                            }
                        },
                    };
                    let name = match fields.get(1) {
                        Some(Value::String(s)) => interner::resolve(*s).to_string(),
                        _ => format!("loco_{}", id.get()),
                    };
                    self.loco_map.insert(*def, id);
                    self.bind_loco_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Roster {
                        id,
                        name,
                        functions: String::new(),
                    })
                }
                DeviceKind::ImplicitLoco => {
                    continue; // internal, not user-facing
                }
                DeviceKind::Roster => {
                    let loco_id = extract_loco_id(&fields[0], &mut self.errors, root.span);
                    let name = extract_string(&fields[1], &mut self.errors, root.span);
                    ExrailItem::Definition(ExrailDefinition::Roster {
                        id: loco_id,
                        name,
                        functions: String::new(),
                    })
                }
            };
            definitions.push(item);
        }
        definitions
    }
}

// ── Free Functions — Field Extractors ────────────────────────

fn extract_vpin(value: &Value, errors: &mut Vec<LowerError>, span: SimpleSpan) -> VPin {
    match value {
        Value::Int(n) => match i16::try_from(*n) {
            Ok(v) => VPin::new(v).unwrap_or_else(|| {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                VPin::new_checked(0)
            }),
            Err(_) => {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                VPin::new_checked(0)
            }
        },
        Value::UnallocatedPin => {
            errors.push(LowerError::new(LowerErrorKind::UnallocatedPin, span));
            VPin::new_checked(0)
        }
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            VPin::new_checked(0)
        }
    }
}

fn extract_dcc_addr(value: &Value, errors: &mut Vec<LowerError>, span: SimpleSpan) -> DccAddress {
    match value {
        Value::Int(n) => match u16::try_from(*n) {
            Ok(v) => DccAddress::new(v).unwrap_or_else(|| {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                DccAddress::new_checked(1)
            }),
            Err(_) => {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                DccAddress::new_checked(1)
            }
        },
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            DccAddress::new_checked(1)
        }
    }
}

fn extract_dcc_subaddr(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> DccSubaddr {
    match value {
        Value::Int(n) => match u8::try_from(*n) {
            Ok(v) => DccSubaddr::new(v).unwrap_or_else(|| {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                DccSubaddr::new_checked(0)
            }),
            Err(_) => {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                DccSubaddr::new_checked(0)
            }
        },
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            DccSubaddr::new_checked(0)
        }
    }
}

fn extract_angle(value: &Value, errors: &mut Vec<LowerError>, span: SimpleSpan) -> ServoAngle {
    match value {
        Value::Int(n) => match u16::try_from(*n) {
            Ok(v) => ServoAngle::new(v).unwrap_or_else(|| {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                ServoAngle::new_checked(0)
            }),
            Err(_) => {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                ServoAngle::new_checked(0)
            }
        },
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            ServoAngle::new_checked(0)
        }
    }
}

fn extract_loco_id(value: &Value, errors: &mut Vec<LowerError>, span: SimpleSpan) -> LocoId {
    match value {
        Value::Int(n) => match u16::try_from(*n) {
            Ok(v) => LocoId::new(v).unwrap_or_else(|| {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                LocoId::new_checked(1)
            }),
            Err(_) => {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                LocoId::new_checked(1)
            }
        },
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            LocoId::new_checked(1)
        }
    }
}

fn extract_string(value: &Value, errors: &mut Vec<LowerError>, span: SimpleSpan) -> String {
    match value {
        Value::String(s) => interner::resolve(*s).to_string(),
        Value::Int(n) => n.to_string(),
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            String::new()
        }
    }
}

fn parse_profile(value: &Value, errors: &mut Vec<LowerError>, span: SimpleSpan) -> ServoProfile {
    match value {
        Value::String(s) => match interner::resolve(*s) {
            "instant" | "Instant" => ServoProfile::Instant,
            "fast" | "Fast" => ServoProfile::Fast,
            "medium" | "Medium" => ServoProfile::Medium,
            "slow" | "Slow" => ServoProfile::Slow,
            "bounce" | "Bounce" => ServoProfile::Bounce,
            _ => {
                errors.push(LowerError::new(LowerErrorKind::FieldError, span));
                ServoProfile::Medium
            }
        },
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            ServoProfile::Medium
        }
    }
}

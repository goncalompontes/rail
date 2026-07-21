//! Device lowering — converts init body expressions to EXRAIL definitions.
use chumsky::span::{SimpleSpan, Span};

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
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnloweredDevice,
                    root.span,
                ));
                continue;
            };
            let dev = self.program.store.device(*def);
            let item = match dev.kind {
                DeviceKind::PinTurnout => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::PinTurnout {
                        id, vpin, description: None })
                }
                DeviceKind::DccTurnout => {
                    let addr = extract_dcc_addr(&fields[0], &mut self.errors, root.span);
                    let subaddr = extract_dcc_subaddr(&fields[1], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Turnout {
                        id, addr, subaddr, description: None })
                }
                DeviceKind::ServoTurnout => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let active = extract_angle(&fields[1], &mut self.errors, root.span);
                    let inactive = extract_angle(&fields[2], &mut self.errors, root.span);
                    let profile = parse_profile(&fields[3], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::ServoTurnout {
                        id, vpin, active, inactive, profile, description: None })
                }
                DeviceKind::VirtualTurnout => {
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::VirtualTurnout {
                        id, description: None })
                }
                DeviceKind::Turnout => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let id = match self.alloc_turnout_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.turnout_map.insert(*def, id);
                    self.bind_turnout_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::PinTurnout {
                        id, vpin, description: None })
                }
                DeviceKind::DccSignal => {
                    let addr = extract_dcc_addr(&fields[0], &mut self.errors, root.span);
                    let subaddr = extract_dcc_subaddr(&fields[1], &mut self.errors, root.span);
                    let id = match self.alloc_signal_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.signal_map.insert(*def, id);
                    self.bind_signal_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::DccSignal {
                        id, addr, subaddr })
                }
                DeviceKind::ServoSignal => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let red = extract_angle(&fields[1], &mut self.errors, root.span);
                    let amber = extract_angle(&fields[2], &mut self.errors, root.span);
                    let green = extract_angle(&fields[3], &mut self.errors, root.span);
                    let id = match self.alloc_signal_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.signal_map.insert(*def, id);
                    self.bind_signal_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::ServoSignal {
                        id, vpin, red, amber, green })
                }
                DeviceKind::Signal => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let id = match self.alloc_signal_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.signal_map.insert(*def, id);
                    self.bind_signal_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Signal {
                        id,
                        kind: SignalKind::Standard,
                        vpin,
                    })
                }
                DeviceKind::Sensor => {
                    let vpin = extract_vpin(&fields[0], &mut self.errors, root.span);
                    let id = match self.alloc_sensor_id() {
                        Some(id) => id,
                        None => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.sensor_map.insert(*def, id);
                    self.bind_sensor_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Sensor { id, vpin })
                }
                DeviceKind::Loco => {
                    let addr_val = match &fields[0] {
                        Value::Int(n) => *n,
                        _ => {
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                root.span,
                            ));
                            0
                        }
                    };
                    let id = match u16::try_from(addr_val)
                        .ok()
                        .and_then(LocoId::new)
                    {
                        Some(id) => id,
                        None => {
                            match self.alloc_loco_id() {
                                Some(id) => id,
                                None => {
                                    self.errors.push(LowerError::new(
                                        LowerErrorKind::FieldError,
                                        SimpleSpan::new((), 0..0),
                                    ));
                                    continue;
                                }
                            }
                        }
                    };
                    let name = match fields.get(1) {
                        Some(Value::String(s)) => Some(interner::resolve(*s).to_string()),
                        _ => Some(format!("loco_{}", id.get())),
                    };
                    self.loco_map.insert(*def, id);
                    self.bind_loco_map.insert(bind_id, id);
                    ExrailItem::Definition(ExrailDefinition::Roster {
                        id,
                        address: addr_val as u64,
                        name,
                    })
                }
                DeviceKind::ImplicitLoco => {
                    continue; // internal, not user-facing
                }
                DeviceKind::Roster => {
                    let loco_id =
                        extract_loco_id(&fields[0], &mut self.errors, root.span);
                    let address = match &fields[0] {
                        Value::Int(n) => *n as u64,
                        _ => 0,
                    };
                    let name = extract_string(&fields[1], &mut self.errors, root.span);
                    let name = if name.is_empty() { None } else { Some(name) };
                    ExrailItem::Definition(ExrailDefinition::Roster {
                        id: loco_id,
                        address,
                        name,
                    })
                }
            };
            definitions.push(item);
        }
        definitions
    }
}

// ── Free Functions — Field Extractors ────────────────────────

fn extract_vpin(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> VPin {
    match value {
        Value::Int(n) => match u16::try_from(*n) {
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

fn extract_dcc_addr(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> DccAddress {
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

fn extract_angle(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> ServoAngle {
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

fn extract_loco_id(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> LocoId {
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

fn extract_string(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> String {
    match value {
        Value::String(s) => interner::resolve(*s).to_string(),
        Value::Int(n) => n.to_string(),
        _ => {
            errors.push(LowerError::new(LowerErrorKind::FieldError, span));
            String::new()
        }
    }
}

fn parse_profile(
    value: &Value,
    errors: &mut Vec<LowerError>,
    span: SimpleSpan,
) -> ServoProfile {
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

//! HIR→EXRAIL lowering pass.
//!
//! Walks the optimized HirProgram (with allocated VPINs, const-folded device
//! values, and resolved IntrinsicCalls) and produces an ExrailProgram.
//!
//! ## Pass Structure
//!
//! - **Pass 0**: Device definitions from init bodies
//! - **Pass 1**: Procedure bodies → sequences, startup → SEQUENCE(0)

use std::collections::HashMap;

use chumsky::span::{SimpleSpan, Span};

use crate::interner;
use crate::recode::error::{LowerError, LowerErrorKind};
use crate::recode::hir::{
    HirBlock, HirExpr, HirExprKind, HirProgram, HirStmt, HirTerminator, IntrinsicCall, Value,
};
use crate::recode::hw::allocator::AllocationResult;
use crate::recode::id_vec::{Id, IdVec};
use crate::recode::ty::{BindDef, DeviceDef, DeviceKind, ProcDef, ProcKind};

use super::ir::*;
use super::types::*;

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
    pub proc_seq_map: HashMap<Id<ProcDef>, SequenceId>,
    pub errors: Vec<LowerError>,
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
            proc_seq_map: HashMap::new(),
            errors: Vec::new(),
        }
    }

    // ── Pass 0: Device definitions from init bodies ───────────

    /// Walk all init bodies after optimization and extract ExrailDefinitions.
    ///
    /// Each init body root should be `Const(Value::Device{def, fields})` after
    /// const_fold. Non-device composites are skipped. Non-const roots produce
    /// an `UnloweredDevice` error.
    fn lower_init_bodies(&mut self) -> Vec<ExrailItem> {
        let mut definitions = Vec::new();
        let bind_ids: Vec<Id<BindDef>> = self.program.init_bodies.keys().collect();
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
                            self.errors.push(LowerError::new(
                                LowerErrorKind::FieldError,
                                SimpleSpan::new((), 0..0),
                            ));
                            continue;
                        }
                    };
                    self.signal_map.insert(*def, id);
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
                    ExrailItem::Definition(ExrailDefinition::Sensor { id, vpin })
                }
                DeviceKind::Loco => {
                    // F-32: Extract DCC address from fields[0] as the roster loco ID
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
                            // Fall back to auto-increment if address is out of range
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

    // ── Pass 1: Procedure bodies ─────────────────────────────

    /// Lower all procedure bodies to ExrailSequences.
    ///
    /// Startup proc is handled separately. Each proc gets a sequential
    /// SequenceId. The proc_seq_map is populated for CALL resolution.
    fn lower_all_procs(&mut self) -> Vec<ExrailItem> {
        let mut sequences = Vec::new();
        let proc_ids: Vec<Id<ProcDef>> = self.program.proc_bodies.keys().collect();
        for proc_id in proc_ids {
            // Skip startup proc — handled separately
            if Some(proc_id) == self.program.startup_proc {
                continue;
            }
            let Some(hir_proc) = self.program.proc_bodies.get(proc_id) else {
                continue;
            };
            let Some(seq_id) = self.allocate_seq_id() else {
                self.errors.push(LowerError::new(
                    LowerErrorKind::SequenceIdOverflow,
                    SimpleSpan::new((), 0..0),
                ));
                continue;
            };
            let block = self.lower_block(&hir_proc.body);
            let proc_def = self.program.store.proc(proc_id);
            let name = interner::resolve(proc_def.name);
            self.proc_seq_map.insert(proc_id, seq_id);
            let seq = match hir_proc.kind {
                ProcKind::Proc => ExrailSequence::Sequence {
                    id: seq_id,
                    block,
                },
                ProcKind::Route => ExrailSequence::Route {
                    id: seq_id,
                    description: Some(name.to_string()),
                    block,
                },
                ProcKind::Automation => ExrailSequence::Automation {
                    id: seq_id,
                    description: Some(name.to_string()),
                    block,
                },
            };
            sequences.push(ExrailItem::Sequence(seq));
        }
        sequences
    }

    /// Lower the startup block to SEQUENCE(0).
    fn lower_startup(&mut self) -> Option<ExrailItem> {
        let proc_id = self.program.startup_proc?;
        let hir_proc = self.program.proc_bodies.get(proc_id)?;
        let block = self.lower_block(&hir_proc.body);
        Some(ExrailItem::Sequence(ExrailSequence::Sequence {
            id: SequenceId::new_checked(0),
            block,
        }))
    }

    // ── Block / Stmt / Expr lowering ─────────────────────────

    /// Lower a HirBlock to an ExrailBlock (flattens nested blocks).
    fn lower_block(&mut self, hir_block: &HirBlock) -> ExrailBlock {
        let mut stmts = Vec::new();
        for stmt in &hir_block.stmts {
            stmts.extend(self.lower_stmt(stmt, &hir_block.exprs));
        }
        // Lower the terminator (tail expression)
        match &hir_block.terminator {
            HirTerminator::Expr(expr_id) => {
                stmts.extend(self.lower_expr(&hir_block.exprs, *expr_id));
            }
            HirTerminator::Unit => {}
        }
        ExrailBlock { stmts }
    }

    /// Lower a HirStmt to zero or more ExrailStmts.
    fn lower_stmt(
        &mut self,
        stmt: &HirStmt,
        exprs: &IdVec<HirExpr>,
    ) -> Vec<ExrailStmt> {
        match stmt {
            HirStmt::Expr(expr_id) => self.lower_expr(exprs, *expr_id),
            HirStmt::Block(block) => self.lower_block(block).stmts,
            HirStmt::Binding { value, .. } => self.lower_expr(exprs, *value),
            // F-35: Lower launch/fork/send as regular calls
            HirStmt::Launch { call } => self.lower_expr(exprs, *call),
            HirStmt::Fork { call } => self.lower_expr(exprs, *call),
            HirStmt::Send { loco, call } => {
                let mut stmts = Vec::new();
                stmts.extend(self.lower_expr(exprs, *loco));
                stmts.extend(self.lower_expr(exprs, *call));
                stmts
            }
        }
    }

    /// Lower a HIR expression in statement position to ExrailStmts.
    fn lower_expr(
        &mut self,
        exprs: &IdVec<HirExpr>,
        id: Id<HirExpr>,
    ) -> Vec<ExrailStmt> {
        let expr = &exprs[id];
        match &expr.kind {
            HirExprKind::IntrinsicCall(ic) => {
                vec![self.lower_intrinsic_call(exprs, ic)]
            }
            HirExprKind::Call { callee, args: _args } => {
                if let Some(seq_id) = self.proc_seq_map.get(callee) {
                    vec![ExrailStmt::ControlFlow(ControlFlowCommand::Call {
                        sequence_id: *seq_id,
                    })]
                } else {
                    self.errors.push(LowerError::new(
                        LowerErrorKind::UnresolvedDevice,
                        expr.span,
                    ));
                    vec![]
                }
            }
            HirExprKind::Const(_) => vec![], // no-op in statement position
            HirExprKind::Block(block) => self.lower_block(block).stmts,
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnlowerableExpression,
                    expr.span,
                ));
                vec![]
            }
        }
    }

    // ── Intrinsic calls ──────────────────────────────────────

    /// Lower an IntrinsicCall to a single ExrailStmt.
    ///
    /// Reads device references from the const-folded `Const(Value::Device{...})`
    /// expressions and resolves EXRAIL IDs via the maps populated in Pass 0.
    fn lower_intrinsic_call(
        &mut self,
        exprs: &IdVec<HirExpr>,
        ic: &IntrinsicCall,
    ) -> ExrailStmt {
        match ic {
            // ── Turnout ──────────────────────────────────
            IntrinsicCall::TurnoutThrow { device } => {
                let turnout_id = self.read_turnout_id(exprs, *device);
                ExrailStmt::Turnout(TurnoutCommand::Throw { turnout_id })
            }
            IntrinsicCall::TurnoutClose { device } => {
                let turnout_id = self.read_turnout_id(exprs, *device);
                ExrailStmt::Turnout(TurnoutCommand::Close { turnout_id })
            }

            // ── Signal ───────────────────────────────────
            IntrinsicCall::SignalRed { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                ExrailStmt::Signal(SignalCommand::Red { signal_id })
            }
            IntrinsicCall::SignalGreen { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                ExrailStmt::Signal(SignalCommand::Green { signal_id })
            }
            IntrinsicCall::SignalAmber { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                ExrailStmt::Signal(SignalCommand::Amber { signal_id })
            }

            // ── Sensor ───────────────────────────────────
            IntrinsicCall::SensorWait { device } => {
                let vpin = self.read_vpin(exprs, *device);
                ExrailStmt::Wait(WaitCommand::At { vpin })
            }

            // ── Loco ─────────────────────────────────────
            // F-34: Use ExplicitLocoCommand with loco_id resolved from loco_map
            IntrinsicCall::LocoForward { device, speed } => {
                let loco_id = self.read_loco_id(exprs, *device);
                let speed_val = eval_int_i64(exprs, *speed);
                let speed = match speed_val
                    .and_then(|s| u8::try_from(s).ok())
                    .and_then(Speed::new)
                {
                    Some(s) => s,
                    None => {
                        self.errors.push(LowerError::new(
                            LowerErrorKind::FieldError,
                            exprs[*speed].span,
                        ));
                        Speed::new_checked(0)
                    }
                };
                ExrailStmt::ExplicitLoco(ExplicitLocoCommand::Fwd { loco_id, speed })
            }
            IntrinsicCall::LocoReverse { device, speed } => {
                let loco_id = self.read_loco_id(exprs, *device);
                let speed_val = eval_int_i64(exprs, *speed);
                let speed = match speed_val
                    .and_then(|s| u8::try_from(s).ok())
                    .and_then(Speed::new)
                {
                    Some(s) => s,
                    None => {
                        self.errors.push(LowerError::new(
                            LowerErrorKind::FieldError,
                            exprs[*speed].span,
                        ));
                        Speed::new_checked(0)
                    }
                };
                ExrailStmt::ExplicitLoco(ExplicitLocoCommand::Rev { loco_id, speed })
            }
            IntrinsicCall::LocoStop { device } => {
                let loco_id = self.read_loco_id(exprs, *device);
                ExrailStmt::ExplicitLoco(ExplicitLocoCommand::Stop { loco_id })
            }
            IntrinsicCall::LocoSetSpeed { device, speed } => {
                let loco_id = self.read_loco_id(exprs, *device);
                let speed_val = eval_int_i64(exprs, *speed);
                let speed = match speed_val
                    .and_then(|s| u8::try_from(s).ok())
                    .and_then(Speed::new)
                {
                    Some(s) => s,
                    None => {
                        self.errors.push(LowerError::new(
                            LowerErrorKind::FieldError,
                            exprs[*speed].span,
                        ));
                        Speed::new_checked(0)
                    }
                };
                ExrailStmt::ExplicitLoco(ExplicitLocoCommand::SetSpeed {
                    loco_id,
                    speed,
                })
            }
            IntrinsicCall::LocoFunctionOn { device, n } => {
                let loco_id = self.read_loco_id(exprs, *device);
                let fn_val = eval_int_i64(exprs, *n);
                let func = match fn_val
                    .and_then(|s| u8::try_from(s).ok())
                    .and_then(FuncIdx::new)
                {
                    Some(f) => f,
                    None => {
                        self.errors.push(LowerError::new(
                            LowerErrorKind::FieldError,
                            exprs[*n].span,
                        ));
                        FuncIdx::new_checked(0)
                    }
                };
                ExrailStmt::Function(FunctionCommand::On { loco_id, func })
            }
            IntrinsicCall::LocoFunctionOff { device, n } => {
                let loco_id = self.read_loco_id(exprs, *device);
                let fn_val = eval_int_i64(exprs, *n);
                let func = match fn_val
                    .and_then(|s| u8::try_from(s).ok())
                    .and_then(FuncIdx::new)
                {
                    Some(f) => f,
                    None => {
                        self.errors.push(LowerError::new(
                            LowerErrorKind::FieldError,
                            exprs[*n].span,
                        ));
                        FuncIdx::new_checked(0)
                    }
                };
                ExrailStmt::Function(FunctionCommand::Off { loco_id, func })
            }
        }
    }
}

// ── Device ID Resolution Helpers ─────────────────────────────

impl<'a> LowerCtx<'a> {
    fn read_turnout_id(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
    ) -> TurnoutId {
        match &exprs[device].kind {
            HirExprKind::Const(Value::Device { def, .. }) => self
                .turnout_map
                .get(def)
                .copied()
                .unwrap_or_else(|| {
                    // If not found, use default — will produce wrong EXRAIL but
                    // won't crash. Error already recorded in Pass 0.
                    TurnoutId::new_checked(1)
                }),
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnresolvedDevice,
                    exprs[device].span,
                ));
                TurnoutId::new_checked(1)
            }
        }
    }

    fn read_signal_id(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
    ) -> SignalId {
        match &exprs[device].kind {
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

    fn read_loco_id(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
    ) -> LocoId {
        match &exprs[device].kind {
            HirExprKind::Const(Value::Device { def, .. }) => self
                .loco_map
                .get(def)
                .copied()
                .unwrap_or_else(|| LocoId::new_checked(1)),
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnresolvedDevice,
                    exprs[device].span,
                ));
                LocoId::new_checked(1)
            }
        }
    }

    fn read_vpin(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
    ) -> VPin {
        match &exprs[device].kind {
            HirExprKind::Const(Value::Device { fields, .. }) => {
                self.read_vpin_from_fields(exprs, fields, device)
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
    ) -> VPin {
        let vpin = match fields.first() {
            Some(Value::Int(n)) => u16::try_from(*n).ok().and_then(VPin::new),
            _ => None,
        };
        match vpin {
            Some(vpin) => vpin,
            None => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::FieldError,
                    exprs[device].span,
                ));
                VPin::new_checked(0)
            }
        }
    }
}

// ── ID Allocators ────────────────────────────────────────────

impl<'a> LowerCtx<'a> {
    /// Allocate the next sequence ID, returning `None` if exhausted.
    fn allocate_seq_id(&mut self) -> Option<SequenceId> {
        let id = self.next_seq_id;
        self.next_seq_id = id.next()?;
        Some(id)
    }

    fn alloc_turnout_id(&mut self) -> Option<TurnoutId> {
        let id = self.next_turnout_id;
        self.next_turnout_id =
            TurnoutId::new(self.next_turnout_id.get() + 1)?;
        Some(id)
    }

    fn alloc_signal_id(&mut self) -> Option<SignalId> {
        let id = self.next_signal_id;
        self.next_signal_id =
            SignalId::new(self.next_signal_id.get() + 1)?;
        Some(id)
    }

    fn alloc_sensor_id(&mut self) -> Option<SensorId> {
        let id = self.next_sensor_id;
        self.next_sensor_id =
            SensorId::new(self.next_sensor_id.get() + 1)?;
        Some(id)
    }

    fn alloc_loco_id(&mut self) -> Option<LocoId> {
        let id = self.next_loco_id;
        self.next_loco_id = LocoId::new(self.next_loco_id.get() + 1)?;
        Some(id)
    }
}

// ── Public API ───────────────────────────────────────────────

impl HirProgram {
    /// Lower the optimized HIR program to an EXRAIL program.
    ///
    /// Takes the HW allocation result so hardware mapping info is available.
    ///
    /// Returns an error vector if lowering encountered unrecoverable
    /// constructs (non-const devices, unresolved references, etc.).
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

// ── Free Functions — Field Extractors ────────────────────────
// F-33: All extraction functions push errors on failure before returning defaults.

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

fn eval_int_i64(exprs: &IdVec<HirExpr>, id: Id<HirExpr>) -> Option<i64> {
    match &exprs[id].kind {
        HirExprKind::Const(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recode::store::DefStore;
    use crate::recode::ty::{BindDef, DeviceDef, DeviceKind, Ty};
    use crate::recode::hir::{
        HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt, HirTerminator, IdMap,
        InitBody, IntrinsicCall, Value,
    };
    use crate::recode::id_vec::IdVec;
    use smolvec::SmolVec;
    use crate::ast::BinaryOp;

    #[test]
    fn lower_turnout_definition() {
        let mut store = DefStore::new();
        let device_id = store.insert_device(DeviceDef {
            kind: DeviceKind::Turnout,
            fields: SmolVec::new(),
            methods: SmolVec::new(),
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
        });

        let mut exprs = IdVec::new();
        let root = exprs.insert(HirExpr {
            kind: HirExprKind::Const(Value::Device {
                def: device_id,
                // fields[0] = DCC address 3, fields[1] = optional name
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
            name: crate::interner::intern("test_proc"),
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
            name: crate::interner::intern("bad_proc"),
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

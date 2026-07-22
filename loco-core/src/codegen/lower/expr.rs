//! Expression lowering — lowers HIR expressions and statements to EXRAIL commands.
use crate::codegen::ir::*;
use crate::codegen::types::*;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::ir::free_intrinsic::FreeIntrinsicCall;
use crate::semantic::ir::program::{HirBlock, HirExpr, HirExprKind, HirStmt, HirTerminator};
use crate::semantic::ir::ty::{DeviceKind, Ty};
use crate::semantic::ir::value::{IntrinsicCall, Value};
use crate::shared::interner;

use super::ctx::{DeviceCondition, LowerCtx};

// ── Block / Stmt / Expr lowering ─────────────────────────

impl<'a> LowerCtx<'a> {
    /// Lower a HirBlock to an ExrailBlock (flattens nested blocks).
    pub fn lower_block(&mut self, hir_block: &HirBlock) -> ExrailBlock {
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
    fn lower_stmt(&mut self, stmt: &HirStmt, exprs: &IdVec<HirExpr>) -> Vec<ExrailStmt> {
        match stmt {
            HirStmt::Expr(expr_id) => self.lower_expr(exprs, *expr_id),
            HirStmt::Block(block) => self.lower_block(block).stmts,
            HirStmt::Binding { value, .. } => self.lower_expr(exprs, *value),
            HirStmt::Launch { call } => match self.proc_seq_id_of_call(exprs, *call) {
                Some(sequence_id) => {
                    vec![ExrailStmt::ControlFlow(ControlFlowCommand::Start {
                        sequence_id,
                    })]
                }
                None => vec![],
            },
            HirStmt::Fork { call } => match self.proc_seq_id_of_call(exprs, *call) {
                Some(sequence_id) => {
                    vec![ExrailStmt::ControlFlow(ControlFlowCommand::StartShared {
                        sequence_id,
                    })]
                }
                None => vec![],
            },
            HirStmt::Send { loco, call } => match self.proc_seq_id_of_call(exprs, *call) {
                Some(sequence_id) => {
                    let loco_id = self.read_loco_id(exprs, *loco);
                    vec![ExrailStmt::ControlFlow(ControlFlowCommand::SendLoco {
                        loco_id,
                        sequence_id,
                    })]
                }
                None => vec![],
            },
        }
    }

    /// Resolve a `launch`/`fork`/`send` target's proc call down to its
    /// EXRAIL sequence id, pushing an error if `call` isn't a bare proc
    /// call or the callee has no known sequence.
    fn proc_seq_id_of_call(
        &mut self,
        exprs: &IdVec<HirExpr>,
        call: Id<HirExpr>,
    ) -> Option<SequenceId> {
        let expr = &exprs[call];
        let HirExprKind::Call { callee, .. } = &expr.kind else {
            self.errors.push(LowerError::new(
                LowerErrorKind::UnlowerableExpression,
                expr.span,
            ));
            return None;
        };
        match self.proc_seq_map.get(callee) {
            Some(seq_id) => Some(*seq_id),
            None => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::UnresolvedDevice, expr.span));
                None
            }
        }
    }

    /// Lower a HIR expression in statement position to ExrailStmts.
    fn lower_expr(&mut self, exprs: &IdVec<HirExpr>, id: Id<HirExpr>) -> Vec<ExrailStmt> {
        let expr = &exprs[id];
        match &expr.kind {
            HirExprKind::IntrinsicCall(ic) => self.lower_intrinsic_call(exprs, ic),
            HirExprKind::FreeIntrinsicCall(fc) => self.lower_free_intrinsic_call(exprs, fc),
            HirExprKind::Call {
                callee,
                args: _args,
            } => {
                if let Some(seq_id) = self.proc_seq_map.get(callee) {
                    vec![ExrailStmt::ControlFlow(ControlFlowCommand::Call {
                        sequence_id: *seq_id,
                    })]
                } else {
                    self.errors
                        .push(LowerError::new(LowerErrorKind::UnresolvedDevice, expr.span));
                    vec![]
                }
            }
            HirExprKind::Const(_) => vec![], // no-op in statement position
            HirExprKind::Block(block) => self.lower_block(block).stmts,
            // if/else: the cond must be a device-condition intrinsic call.
            // Bool conditions are const-folded before lowering; runtime
            // bool expressions are not expressible in EXRAIL without
            // assigned VPINs (which requires a sensor abstraction that
            // doesn't exist yet).
            HirExprKind::If { cond, then, else_ } => {
                self.lower_if_expr(exprs, *cond, *then, *else_, expr.span)
            }
            _ => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnlowerableExpression,
                    expr.span,
                ));
                vec![]
            }
        }
    }

    // ── If-expression lowering ────────────────────────────────

    /// Lower a HIR if-expression to an EXRAIL `If` statement.
    /// The condition must be a device-condition intrinsic call
    /// (Bool conditions are const-folded before this point).
    fn lower_if_expr(
        &mut self,
        exprs: &IdVec<HirExpr>,
        cond: Id<HirExpr>,
        then: Id<HirExpr>,
        else_: Option<Id<HirExpr>>,
        span: crate::shared::span::Span,
    ) -> Vec<ExrailStmt> {
        let condition = match self.resolve_if_condition(exprs, cond) {
            Some(c) => c,
            None => {
                self.errors.push(
                    LowerError::new(LowerErrorKind::UnlowerableExpression, span).with_note(
                        "if condition must be a device method call (e.g. signal.is_red())",
                    ),
                );
                return vec![];
            }
        };
        let then_block = self.lower_block(match &exprs[then].kind {
            HirExprKind::Block(b) => b,
            _ => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::UnlowerableExpression, span));
                return vec![];
            }
        });
        let else_block = match else_ {
            Some(else_id) => {
                let expr = &exprs[else_id];
                match &expr.kind {
                    HirExprKind::Block(b) => self.lower_block(b),
                    _ => {
                        self.errors
                            .push(LowerError::new(LowerErrorKind::UnlowerableExpression, span));
                        ExrailBlock { stmts: vec![] }
                    }
                }
            }
            None => ExrailBlock { stmts: vec![] },
        };
        vec![ExrailStmt::If {
            condition,
            then_block,
            else_block,
        }]
    }

    /// Try to resolve an if-condition expr to an `IfCondition`.
    fn resolve_if_condition(
        &mut self,
        exprs: &IdVec<HirExpr>,
        cond: Id<HirExpr>,
    ) -> Option<IfCondition> {
        Some(match self.resolve_device_condition(exprs, cond)? {
            DeviceCondition::Red(signal_id) => IfCondition::Red { signal_id },
            DeviceCondition::Amber(signal_id) => IfCondition::Amber { signal_id },
            DeviceCondition::Green(signal_id) => IfCondition::Green { signal_id },
            DeviceCondition::Closed(turnout_id) => IfCondition::Closed { turnout_id },
            DeviceCondition::Thrown(turnout_id) => IfCondition::Thrown { turnout_id },
            DeviceCondition::Active(vpin) => IfCondition::Active { vpin },
        })
    }

    /// Resolves a device-condition-method call expr (`signal.is_red()`,
    /// `sensor.is_active()`, etc.) to the id it identifies — the shared
    /// "read the id off the HIR device expr" logic used by both `if`
    /// conditions (`resolve_if_condition`, above) and event-handler
    /// triggers (`resolve_event_trigger`, `codegen/lower/events.rs`), so
    /// the two can't independently drift out of sync with each other.
    pub(super) fn resolve_device_condition(
        &mut self,
        exprs: &IdVec<HirExpr>,
        cond: Id<HirExpr>,
    ) -> Option<DeviceCondition> {
        let HirExprKind::IntrinsicCall(ic) = &exprs[cond].kind else {
            return None;
        };
        Some(match ic {
            IntrinsicCall::SignalIsRed { device } => {
                DeviceCondition::Red(self.read_signal_id(exprs, *device))
            }
            IntrinsicCall::SignalIsGreen { device } => {
                DeviceCondition::Green(self.read_signal_id(exprs, *device))
            }
            IntrinsicCall::SignalIsAmber { device } => {
                DeviceCondition::Amber(self.read_signal_id(exprs, *device))
            }
            IntrinsicCall::TurnoutIsClosed { device } => {
                DeviceCondition::Closed(self.read_turnout_id(exprs, *device))
            }
            IntrinsicCall::TurnoutIsThrown { device } => {
                DeviceCondition::Thrown(self.read_turnout_id(exprs, *device))
            }
            IntrinsicCall::SensorIsActive { device } => {
                DeviceCondition::Active(self.read_vpin(exprs, *device))
            }
            _ => return None,
        })
    }

    // ── Intrinsic calls ──────────────────────────────────────

    /// Lower an IntrinsicCall to zero or more ExrailStmts.
    fn lower_intrinsic_call(
        &mut self,
        exprs: &IdVec<HirExpr>,
        ic: &IntrinsicCall,
    ) -> Vec<ExrailStmt> {
        match ic {
            IntrinsicCall::TurnoutThrow { device } => {
                let turnout_id = self.read_turnout_id(exprs, *device);
                vec![ExrailStmt::Turnout(TurnoutCommand::Throw { turnout_id })]
            }
            IntrinsicCall::TurnoutClose { device } => {
                let turnout_id = self.read_turnout_id(exprs, *device);
                vec![ExrailStmt::Turnout(TurnoutCommand::Close { turnout_id })]
            }

            IntrinsicCall::SignalRed { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                vec![ExrailStmt::Signal(SignalCommand::Red { signal_id })]
            }
            IntrinsicCall::SignalGreen { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                vec![ExrailStmt::Signal(SignalCommand::Green { signal_id })]
            }
            IntrinsicCall::SignalAmber { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                vec![ExrailStmt::Signal(SignalCommand::Amber { signal_id })]
            }

            // `wait()` and `at()` are two Rail-level spellings of the same
            // EXRAIL opcode (`AT(vpin)` is a complete, standalone blocking
            // wait — SPEC.md §7.5 — there's no separate "stop" variant to
            // append).
            IntrinsicCall::SensorWait { device } | IntrinsicCall::SensorAt { device } => {
                let vpin = self.read_vpin(exprs, *device);
                vec![ExrailStmt::Wait(WaitCommand::At { vpin })]
            }

            // Shared between `sensor` and the generic `pin` device type —
            // see the comment on `Latch`/`Unlatch` in device_method.rs.
            IntrinsicCall::Latch { device } => {
                let vpin = self.read_vpin(exprs, *device);
                self.check_flag_vpin(vpin, exprs[*device].span);
                vec![ExrailStmt::Pin(PinCommand::Latch { vpin })]
            }
            IntrinsicCall::Unlatch { device } => {
                let vpin = self.read_vpin(exprs, *device);
                self.check_flag_vpin(vpin, exprs[*device].span);
                vec![ExrailStmt::Pin(PinCommand::Unlatch { vpin })]
            }
            IntrinsicCall::PinSet { device } => {
                let vpin = self.read_vpin(exprs, *device);
                vec![ExrailStmt::Pin(PinCommand::Set { vpin })]
            }
            IntrinsicCall::PinReset { device } => {
                let vpin = self.read_vpin(exprs, *device);
                vec![ExrailStmt::Pin(PinCommand::Reset { vpin })]
            }
            IntrinsicCall::PinBlink { device, on_ms, off_ms } => {
                let vpin = self.read_vpin(exprs, *device);
                let on_ms = self.eval_delay_ms(exprs, *on_ms);
                let off_ms = self.eval_delay_ms(exprs, *off_ms);
                vec![ExrailStmt::Pin(PinCommand::Blink { vpin, on_ms, off_ms })]
            }
            IntrinsicCall::PinFade { device, value, ms } => {
                let vpin = self.read_vpin(exprs, *device);
                let value = self.eval_u64(exprs, *value);
                let ms = self.eval_delay_ms(exprs, *ms);
                vec![ExrailStmt::Pin(PinCommand::Fade { vpin, value, ms })]
            }
            IntrinsicCall::PinServo { device, position, profile, duration } => {
                let vpin = self.read_vpin(exprs, *device);
                let position = self.eval_servo_angle(exprs, *position);
                let profile = self.eval_servo_profile(exprs, *profile);
                let duration = self.eval_delay_ms(exprs, *duration);
                vec![ExrailStmt::Pin(PinCommand::Servo { vpin, position, profile, duration })]
            }
            IntrinsicCall::SensorWaitGte { device, value } => {
                let vpin = self.read_vpin(exprs, *device);
                let value = self.eval_u64(exprs, *value);
                vec![ExrailStmt::Wait(WaitCommand::AtGte { vpin, value })]
            }
            IntrinsicCall::SensorWaitLt { device, value } => {
                let vpin = self.read_vpin(exprs, *device);
                let value = self.eval_u64(exprs, *value);
                vec![ExrailStmt::Wait(WaitCommand::AtLt { vpin, value })]
            }
            IntrinsicCall::SensorWaitTimeout { device, ms } => {
                let vpin = self.read_vpin(exprs, *device);
                let timeout_ms = self.eval_delay_ms(exprs, *ms);
                vec![ExrailStmt::Wait(WaitCommand::AtTimeout { vpin, timeout_ms })]
            }

            IntrinsicCall::SignalWaitRed { device } => {
                let signal_id = self.read_signal_id(exprs, *device);
                vec![ExrailStmt::Wait(WaitCommand::WaitRed { signal_id })]
            }
            IntrinsicCall::SignalBlinkRed { device, on_ms, off_ms } => {
                self.lower_signal_blink(exprs, *device, 0, *on_ms, *off_ms)
            }
            IntrinsicCall::SignalBlinkAmber { device, on_ms, off_ms } => {
                self.lower_signal_blink(exprs, *device, 1, *on_ms, *off_ms)
            }
            IntrinsicCall::SignalBlinkGreen { device, on_ms, off_ms } => {
                self.lower_signal_blink(exprs, *device, 2, *on_ms, *off_ms)
            }
            IntrinsicCall::SignalFadeRed { device, value, ms } => {
                self.lower_signal_fade(exprs, *device, 0, *value, *ms)
            }
            IntrinsicCall::SignalFadeAmber { device, value, ms } => {
                self.lower_signal_fade(exprs, *device, 1, *value, *ms)
            }
            IntrinsicCall::SignalFadeGreen { device, value, ms } => {
                self.lower_signal_fade(exprs, *device, 2, *value, *ms)
            }

            // `loco` (the implicit/ambient binding every proc/route/
            // automation/startup/event-handler body has in scope — see
            // `semantic/check/resolve.rs`'s `inject_loco`) is the task's
            // own current loco: bare `FWD`/`REV`/`STOP`/`SPEED`/`FON`/`FOFF`
            // are exactly the safe, intended real EXRAIL idiom for it — no
            // explicit cab, no concurrency concern, since it's the task
            // acting on itself. A *device-bound* loco (`let l = new loco
            // {..}; l.forward(80);`) is a different, *explicit* reference:
            // it must not disturb whatever loco is implicitly "current" for
            // this task (e.g. another concurrently-running task's
            // SETLOCO). EXRAIL's remote/explicit commands (XFWD/XREV/XFON/
            // XFOFF) exist exactly for that case — no SETLOCO involved.
            IntrinsicCall::LocoForward { device, speed } => {
                let speed_val = self.eval_speed(exprs, *speed);
                if self.is_ambient_loco(exprs, *device) {
                    vec![ExrailStmt::Loco(LocoCommand::Fwd { speed: speed_val })]
                } else {
                    let loco_id = self.read_loco_id(exprs, *device);
                    vec![ExrailStmt::RemoteLoco(RemoteLocoCommand::Fwd {
                        loco_id,
                        speed: speed_val,
                    })]
                }
            }
            IntrinsicCall::LocoReverse { device, speed } => {
                let speed_val = self.eval_speed(exprs, *speed);
                if self.is_ambient_loco(exprs, *device) {
                    vec![ExrailStmt::Loco(LocoCommand::Rev { speed: speed_val })]
                } else {
                    let loco_id = self.read_loco_id(exprs, *device);
                    vec![ExrailStmt::RemoteLoco(RemoteLocoCommand::Rev {
                        loco_id,
                        speed: speed_val,
                    })]
                }
            }
            IntrinsicCall::LocoFunctionOn { device, n } => {
                let func_val = self.eval_func_idx(exprs, *n);
                if self.is_ambient_loco(exprs, *device) {
                    vec![ExrailStmt::Function(FunctionCommand::On { func: func_val })]
                } else {
                    let loco_id = self.read_loco_id(exprs, *device);
                    vec![ExrailStmt::RemoteLoco(RemoteLocoCommand::Fon {
                        loco_id,
                        func: func_val,
                    })]
                }
            }
            IntrinsicCall::LocoFunctionOff { device, n } => {
                let func_val = self.eval_func_idx(exprs, *n);
                if self.is_ambient_loco(exprs, *device) {
                    vec![ExrailStmt::Function(FunctionCommand::Off { func: func_val })]
                } else {
                    let loco_id = self.read_loco_id(exprs, *device);
                    vec![ExrailStmt::RemoteLoco(RemoteLocoCommand::Foff {
                        loco_id,
                        func: func_val,
                    })]
                }
            }
            // `loco.stop()`/`loco.set_speed()` (ambient) are the safe,
            // intended real EXRAIL idiom (bare `STOP`/`SPEED`). On a
            // *device-bound* loco, though, EXRAIL has no explicit-cab form
            // for stop/set-speed (no XSTOP, no XSPEED — confirmed against
            // SPEC.md §9.5's full opcode list). The only way to affect a
            // specific cab's speed there is SETLOCO(addr) + bare STOP/SPEED,
            // which overwrites the task's current loco — and since tasks
            // execute one opcode per `loop()` call with a full round-robin
            // task switch in between (see RUNTIME.md §1.5/§6.7), there is no
            // safe way to save-and-restore that state either (a STASH/
            // PICKUP_STASH bracket around it can be interleaved by another
            // concurrently-running task using the same stash slot). Rather
            // than emit something silently racy under concurrency, this
            // remains unsupported for a device-bound loco specifically.
            IntrinsicCall::LocoStop { device } => {
                if self.is_ambient_loco(exprs, *device) {
                    vec![ExrailStmt::Loco(LocoCommand::Stop)]
                } else {
                    self.errors.push(LowerError::new(
                        LowerErrorKind::NotYetSupported,
                        exprs[*device].span,
                    ).with_note(
                        "loco.stop() on a device-bound loco is unsupported: EXRAIL has no explicit-cab form (no XSTOP) and the only alternative (SETLOCO+STOP) would clobber the task's current loco under concurrency",
                    ));
                    vec![]
                }
            }
            IntrinsicCall::LocoSetSpeed { device, speed } => {
                if self.is_ambient_loco(exprs, *device) {
                    let speed_val = self.eval_speed(exprs, *speed);
                    vec![ExrailStmt::Loco(LocoCommand::SetSpeed { speed: speed_val })]
                } else {
                    self.errors.push(LowerError::new(
                        LowerErrorKind::NotYetSupported,
                        exprs[*device].span,
                    ).with_note(
                        "loco.set_speed() on a device-bound loco is unsupported: EXRAIL has no explicit-cab form (no XSPEED) and the only alternative (SETLOCO+SPEED) would clobber the task's current loco under concurrency",
                    ));
                    vec![]
                }
            }
            IntrinsicCall::SensorAfter { device, ms } => {
                let vpin = self.read_vpin(exprs, *device);
                let ms_val = eval_int_i64(exprs, *ms);
                let debounce_ms = match ms_val
                    .and_then(|v| u32::try_from(v).ok())
                    .and_then(DelayMs::new)
                {
                    Some(d) => d,
                    None => {
                        self.errors
                            .push(LowerError::new(LowerErrorKind::FieldError, exprs[*ms].span));
                        DelayMs::new_checked(0)
                    }
                };
                vec![ExrailStmt::Wait(WaitCommand::After {
                    vpin,
                    debounce_ms: Some(debounce_ms),
                })]
            }
            // Condition-returning device methods never reach here — they're
            // intercepted earlier by `resolve_device_condition` (device
            // condition methods are only legal inside `if`/event-trigger
            // position, enforced at typecheck time by `ConditionOutsideIf`).
            // Spelled out explicitly (no wildcard) so that adding a 21st
            // device method to `device_method.rs` without updating this
            // match is a compile error, not a silent gap.
            IntrinsicCall::SignalIsRed { .. }
            | IntrinsicCall::SignalIsGreen { .. }
            | IntrinsicCall::SignalIsAmber { .. }
            | IntrinsicCall::TurnoutIsClosed { .. }
            | IntrinsicCall::TurnoutIsThrown { .. }
            | IntrinsicCall::SensorIsActive { .. } => unreachable!(
                "condition device method {:?} should have been intercepted by \
                 resolve_device_condition before reaching lower_intrinsic_call",
                ic.method()
            ),
        }
    }

    /// Lower a free (non-device) intrinsic call — `delay(ms)`, etc.
    fn lower_free_intrinsic_call(&mut self, exprs: &IdVec<HirExpr>, fc: &FreeIntrinsicCall) -> Vec<ExrailStmt> {
        match fc {
            FreeIntrinsicCall::Delay { ms } => {
                vec![ExrailStmt::Timing(TimingCommand::Delay { ms: self.eval_delay_ms(exprs, *ms) })]
            }
            FreeIntrinsicCall::DelayMins { mins } => {
                let mins_val = eval_int_i64(exprs, *mins).and_then(|v| u64::try_from(v).ok());
                let mins = match mins_val {
                    Some(m) => m,
                    None => {
                        self.errors
                            .push(LowerError::new(LowerErrorKind::FieldError, exprs[*mins].span));
                        0
                    }
                };
                vec![ExrailStmt::Timing(TimingCommand::DelayMins { mins })]
            }
            FreeIntrinsicCall::DelayRandom { min_ms, max_ms } => {
                vec![ExrailStmt::Timing(TimingCommand::RandWait {
                    min_ms: self.eval_delay_ms(exprs, *min_ms),
                    max_ms: self.eval_delay_ms(exprs, *max_ms),
                })]
            }
            FreeIntrinsicCall::PowerOn {} => {
                vec![ExrailStmt::TrackPower(TrackPowerCommand::PowerOn)]
            }
            FreeIntrinsicCall::PowerOff {} => {
                vec![ExrailStmt::TrackPower(TrackPowerCommand::PowerOff)]
            }
            FreeIntrinsicCall::Join {} => vec![ExrailStmt::Dcc(DccCommand::Join)],
            FreeIntrinsicCall::Unjoin {} => vec![ExrailStmt::Dcc(DccCommand::Unjoin)],
            FreeIntrinsicCall::ReadLoco {} => vec![ExrailStmt::Dcc(DccCommand::ReadLoco)],
            FreeIntrinsicCall::Print { msg } => {
                vec![ExrailStmt::Output(OutputCommand::Print { text: self.eval_string(exprs, *msg) })]
            }
            FreeIntrinsicCall::Serial { msg } => {
                vec![ExrailStmt::Output(OutputCommand::Serial { text: self.eval_string(exprs, *msg) })]
            }
            FreeIntrinsicCall::SetLoco { addr } => {
                let loco_id = self.eval_loco_id(exprs, *addr);
                vec![ExrailStmt::ExplicitLoco(ExplicitLocoCommand::SetLoco { loco_id })]
            }
        }
    }

    /// Evaluate an `Id<HirExpr>` as a constant-folded string, pushing a
    /// `FieldError` (and returning an empty string) on a non-constant or
    /// non-string value.
    fn eval_string(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> String {
        match &exprs[expr_id].kind {
            HirExprKind::Const(Value::String(s)) => interner::resolve(*s).to_string(),
            _ => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::FieldError, exprs[expr_id].span));
                String::new()
            }
        }
    }

    /// Evaluate an `Id<HirExpr>` as a constant-folded integer and convert it
    /// to a `LocoId`, pushing a `FieldError` (and returning a checked 1) on
    /// overflow, zero, or a non-constant value.
    fn eval_loco_id(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> LocoId {
        match eval_int_i64(exprs, expr_id)
            .and_then(|v| u16::try_from(v).ok())
            .and_then(LocoId::new)
        {
            Some(id) => id,
            None => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::FieldError, exprs[expr_id].span));
                LocoId::new_checked(1)
            }
        }
    }

    /// `LATCH(vpin)`/`UNLATCH(vpin)` address a real, fixed-size 256-entry
    /// firmware array (`RMFT2::flags[MAX_FLAGS]`, `MAX_FLAGS=256`) directly
    /// by VPIN — confirmed against `CommandStation-EX`'s own source
    /// (`EXRAIL2.h`/`EXRAIL2.cpp`): `setFlag`/`getFlag` take a `VPIN`
    /// argument and bounds-check it against that same limit
    /// (`static_assert(id>=0 && id<MAX_FLAGS, "Id out of valid range 0-255")`
    /// in `EXRAILAsserts.h`). This is **not** a separate id namespace from
    /// VPIN space — it's the same VPIN space, just capped for this one
    /// feature — so a `sensor`/`pin` device allocated an ordinary VPIN
    /// (this compiler's own `vpin_floor` + normal allocation growth
    /// routinely produces vpins well past 256 once several devices/boards
    /// are declared) can silently produce a `LATCH`/`UNLATCH` line real
    /// firmware rejects outright. Push a `FieldError` instead of emitting
    /// it. Confirmed via `examples/fuzz_exrail_ir.rs` against real
    /// firmware: this exact `static_assert` was the only failure mode
    /// once the other rendering bugs were fixed.
    fn check_flag_vpin(&mut self, vpin: VPin, span: crate::shared::span::Span) {
        if !(0..256).contains(&vpin.get()) {
            self.errors.push(
                LowerError::new(LowerErrorKind::FieldError, span).with_note(format!(
                    "LATCH/UNLATCH can only address VPINs 0-255 (real EXRAIL's `flags[256]` array) — this device's VPIN is {}; use a device allocated within that range instead",
                    vpin.get()
                )),
            );
        }
    }

    /// Is `device` the implicit/ambient `loco` binding (`inject_loco` in
    /// `semantic/check/resolve.rs` gives every proc/route/automation/
    /// startup/event-handler body one), as opposed to a real, explicit
    /// `new loco {..}` device? Every `HirExpr` already carries its resolved
    /// `ty: Ty` from typecheck, so this works uniformly regardless of
    /// whether the receiver expression is a `BindRef` (the common case) or
    /// anything else — no dependency on `read_loco_id`'s `init_bodies`
    /// resolution, which the synthetic ambient bind has no entry in at all
    /// (it's never constructed via `new`).
    fn is_ambient_loco(&self, exprs: &IdVec<HirExpr>, device: Id<HirExpr>) -> bool {
        matches!(
            exprs[device].ty,
            Ty::Device(def) if self.program.store.device(def).kind == DeviceKind::ImplicitLoco
        )
    }

    /// Evaluate an `Id<HirExpr>` as a constant-folded integer and convert it
    /// to a `ServoAngle`, pushing a `FieldError` (and returning a checked 0)
    /// on overflow or a non-constant value.
    fn eval_servo_angle(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> ServoAngle {
        match eval_int_i64(exprs, expr_id)
            .and_then(|v| u16::try_from(v).ok())
            .and_then(ServoAngle::new)
        {
            Some(a) => a,
            None => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::FieldError, exprs[expr_id].span));
                ServoAngle::new_checked(0)
            }
        }
    }

    /// Evaluate an `Id<HirExpr>` as a constant-folded string and parse it as
    /// a `ServoProfile` (`"instant"`/`"fast"`/`"medium"`/`"slow"`/`"bounce"`,
    /// case-insensitive), pushing a `FieldError` (and returning `Medium`) on
    /// an unrecognized profile name or a non-constant value.
    fn eval_servo_profile(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> ServoProfile {
        let profile = match &exprs[expr_id].kind {
            HirExprKind::Const(Value::String(s)) => match interner::resolve(*s) {
                "instant" | "Instant" => Some(ServoProfile::Instant),
                "fast" | "Fast" => Some(ServoProfile::Fast),
                "medium" | "Medium" => Some(ServoProfile::Medium),
                "slow" | "Slow" => Some(ServoProfile::Slow),
                "bounce" | "Bounce" => Some(ServoProfile::Bounce),
                _ => None,
            },
            _ => None,
        };
        profile.unwrap_or_else(|| {
            self.errors
                .push(LowerError::new(LowerErrorKind::FieldError, exprs[expr_id].span));
            ServoProfile::Medium
        })
    }

    /// Evaluate an `Id<HirExpr>` as a constant-folded integer and convert it
    /// to a `DelayMs`, pushing a `FieldError` (and returning a checked 0) on
    /// overflow or a non-constant value.
    fn eval_delay_ms(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> DelayMs {
        match eval_int_i64(exprs, expr_id)
            .and_then(|v| u32::try_from(v).ok())
            .and_then(DelayMs::new)
        {
            Some(d) => d,
            None => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::FieldError, exprs[expr_id].span));
                DelayMs::new_checked(0)
            }
        }
    }

    /// Evaluate an `Id<HirExpr>` as a constant-folded integer and convert it
    /// to a `u64`, pushing a `FieldError` (and returning 0) on a negative
    /// value, overflow, or a non-constant value.
    fn eval_u64(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> u64 {
        match eval_int_i64(exprs, expr_id).and_then(|v| u64::try_from(v).ok()) {
            Some(v) => v,
            None => {
                self.errors
                    .push(LowerError::new(LowerErrorKind::FieldError, exprs[expr_id].span));
                0
            }
        }
    }

    /// Lower `signal.blink_{red,amber,green}(on_ms, off_ms)` — a raw-VPIN
    /// `BLINK` effect on the signal's `field_idx`-th pin (0/1/2 = red/amber/
    /// green), bypassing the `SIGNAL` macro's own red/amber/green semantics.
    fn lower_signal_blink(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
        field_idx: usize,
        on_ms: Id<HirExpr>,
        off_ms: Id<HirExpr>,
    ) -> Vec<ExrailStmt> {
        let vpin = self.read_vpin_at_field(exprs, device, field_idx);
        let on_ms = self.eval_delay_ms(exprs, on_ms);
        let off_ms = self.eval_delay_ms(exprs, off_ms);
        vec![ExrailStmt::Pin(PinCommand::Blink { vpin, on_ms, off_ms })]
    }

    /// Lower `signal.fade_{red,amber,green}(value, ms)` — a raw-VPIN `FADE`
    /// effect on the signal's `field_idx`-th pin, same rationale as
    /// `lower_signal_blink`.
    fn lower_signal_fade(
        &mut self,
        exprs: &IdVec<HirExpr>,
        device: Id<HirExpr>,
        field_idx: usize,
        value: Id<HirExpr>,
        ms: Id<HirExpr>,
    ) -> Vec<ExrailStmt> {
        let vpin = self.read_vpin_at_field(exprs, device, field_idx);
        let value = self.eval_u64(exprs, value);
        let ms = self.eval_delay_ms(exprs, ms);
        vec![ExrailStmt::Pin(PinCommand::Fade { vpin, value, ms })]
    }

    fn eval_speed(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> Speed {
        let speed_val = eval_int_i64(exprs, expr_id);
        match speed_val
            .and_then(|s| u8::try_from(s).ok())
            .and_then(Speed::new)
        {
            Some(s) => s,
            None => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::FieldError,
                    exprs[expr_id].span,
                ));
                Speed::new_checked(0)
            }
        }
    }

    fn eval_func_idx(&mut self, exprs: &IdVec<HirExpr>, expr_id: Id<HirExpr>) -> FuncIdx {
        let fn_val = eval_int_i64(exprs, expr_id);
        match fn_val
            .and_then(|s| u8::try_from(s).ok())
            .and_then(FuncIdx::new)
        {
            Some(f) => f,
            None => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::FieldError,
                    exprs[expr_id].span,
                ));
                FuncIdx::new_checked(0)
            }
        }
    }
}

// ── Free Functions ───────────────────────────────────────────

/// Evaluate a const-folded HIR expression to an `i64`. Returns `None` if
/// the expression is not a const int.
pub(super) fn eval_int_i64(exprs: &IdVec<HirExpr>, id: Id<HirExpr>) -> Option<i64> {
    match &exprs[id].kind {
        HirExprKind::Const(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

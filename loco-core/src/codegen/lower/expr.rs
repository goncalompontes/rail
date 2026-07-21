//! Expression lowering — lowers HIR expressions and statements to EXRAIL commands.
use crate::codegen::ir::*;
use crate::codegen::types::*;
use crate::core::id::Id;
use crate::core::id_vec::IdVec;
use crate::error::{LowerError, LowerErrorKind};
use crate::semantic::ir::program::{HirBlock, HirExpr, HirExprKind, HirStmt, HirTerminator};
use crate::semantic::ir::value::{IntrinsicCall, Value};

use super::ctx::LowerCtx;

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
            // if/else: the cond must be a device-condition intrinsic call.
            // Bool conditions are const-folded before lowering; runtime
            // bool expressions are not expressible in EXRAIL without
            // assigned VPINs (which requires a sensor abstraction that
            // doesn't exist yet).
            HirExprKind::If { cond, then, else_ } => self.lower_if_expr(exprs, *cond, *then, *else_, expr.span),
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
        span: chumsky::span::SimpleSpan,
    ) -> Vec<ExrailStmt> {
        let condition = match self.resolve_if_condition(exprs, cond) {
            Some(c) => c,
            None => {
                self.errors.push(LowerError::new(
                    LowerErrorKind::UnlowerableExpression,
                    span,
                ).with_note(
                    "if condition must be a device method call (e.g. signal.is_red())",
                ));
                return vec![];
            }
        };
        let then_block = self.lower_block(match &exprs[then].kind {
            HirExprKind::Block(b) => b,
            _ => {
                self.errors.push(LowerError::new(LowerErrorKind::UnlowerableExpression, span));
                return vec![];
            }
        });
        let else_block = match else_ {
            Some(else_id) => {
                let expr = &exprs[else_id];
                match &expr.kind {
                    HirExprKind::Block(b) => self.lower_block(b),
                    _ => {
                        self.errors.push(LowerError::new(LowerErrorKind::UnlowerableExpression, span));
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
        match &exprs[cond].kind {
            HirExprKind::IntrinsicCall(ic) => match ic {
                IntrinsicCall::SignalIsRed { device } => {
                    Some(IfCondition::Red { signal_id: self.read_signal_id(exprs, *device) })
                }
                IntrinsicCall::SignalIsGreen { device } => {
                    Some(IfCondition::Green { signal_id: self.read_signal_id(exprs, *device) })
                }
                IntrinsicCall::SignalIsAmber { device } => {
                    Some(IfCondition::Amber { signal_id: self.read_signal_id(exprs, *device) })
                }
                IntrinsicCall::TurnoutIsClosed { device } => {
                    Some(IfCondition::Closed { turnout_id: self.read_turnout_id(exprs, *device) })
                }
                IntrinsicCall::TurnoutIsThrown { device } => {
                    Some(IfCondition::Thrown { turnout_id: self.read_turnout_id(exprs, *device) })
                }
                IntrinsicCall::SensorIsActive { device } => {
                    Some(IfCondition::Active { vpin: self.read_vpin(exprs, *device) })
                }
                _ => None,
            },
            _ => None,
        }
    }

    // ── Intrinsic calls ──────────────────────────────────────

    /// Lower an IntrinsicCall to a single ExrailStmt.
    fn lower_intrinsic_call(
        &mut self,
        exprs: &IdVec<HirExpr>,
        ic: &IntrinsicCall,
    ) -> ExrailStmt {
        match ic {
            IntrinsicCall::TurnoutThrow { device } => {
                let turnout_id = self.read_turnout_id(exprs, *device);
                ExrailStmt::Turnout(TurnoutCommand::Throw { turnout_id })
            }
            IntrinsicCall::TurnoutClose { device } => {
                let turnout_id = self.read_turnout_id(exprs, *device);
                ExrailStmt::Turnout(TurnoutCommand::Close { turnout_id })
            }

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

            IntrinsicCall::SensorWait { device } => {
                let vpin = self.read_vpin(exprs, *device);
                ExrailStmt::Wait(WaitCommand::At { vpin })
            }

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
            _ => unreachable!("condition-method IntrinsicCall not yet wired to EXRAIL lowering")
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

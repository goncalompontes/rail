//! HIR program structures — HirProgram, HirProc, HirBlock, HirExpr, and the expression pool.
use std::sync::Arc;

use crate::shared::span::Span as SimpleSpan;
use smolvec::SmolVec;

use crate::parser::ast::{BinaryOp, UnaryOp};
use crate::core::id::Id;
use crate::core::id_map::IdMap;
use crate::core::id_vec::IdVec;
use crate::semantic::ir::ty::{BindDef, CompDef, ProcDef, ProcKind, Ty};
use crate::semantic::ir::value::{IntrinsicCall, Value};
use crate::semantic::check::store::DefStore;

// ── Proc HIR (one per procedure definition) ───────────────

/// The typed body of a single procedure.
#[derive(Debug, Clone)]
pub struct HirProc {
    /// Whether this is a Proc, Route, or Automation.
    pub kind: ProcKind,
    /// Bind IDs for each parameter, in declaration order.
    /// Populated during resolution, used by monomorphization.
    pub params: SmolVec<Id<BindDef>>,
    /// The procedure body — owns its own expression pool.
    pub body: HirBlock,
}

// ── Blocks and statements ─────────────────────────────────

/// What a block evaluates to.
#[derive(Clone, Debug)]
pub enum HirTerminator {
    /// The block evaluates to this expression (bare tail or explicit return).
    Expr(Id<HirExpr>),
    /// The block evaluates to nothing (empty, ends with semicolon, or bare `return;`).
    Unit,
}

/// A braced block in the HIR.
///
/// Each block owns its own expression pool (`exprs`). Expression IDs
/// are local to the block — they cannot reference expressions in sibling
/// or ancestor blocks. This makes blocks self-contained: passes operate
/// on one block at a time, and inlining is just pool merge + ID rebase.
#[derive(Clone, Debug)]
pub struct HirBlock {
    /// Expression pool local to this block.
    pub exprs: IdVec<HirExpr>,
    /// Statements referencing expressions in `exprs` by `Id<HirExpr>`.
    pub stmts: Vec<HirStmt>,
    /// What this block evaluates to.
    pub terminator: HirTerminator,
}

#[derive(Clone, Debug)]
pub enum HirStmt {
    /// An expression used as a statement (its value is discarded).
    Expr(Id<HirExpr>),
    /// A nested braced block.
    Block(HirBlock),
    /// A `let name = value` binding.
    Binding {
        id: Id<BindDef>,
        value: Id<HirExpr>,
        ty: Ty,
    },
    /// A `launch call_expr` statement.
    Launch { call: Id<HirExpr> },
    /// A `fork call_expr` statement.
    Fork { call: Id<HirExpr> },
    /// A `send loco_expr call_expr` statement.
    Send {
        loco: Id<HirExpr>,
        call: Id<HirExpr>,
    },
}

// ── Expressions ───────────────────────────────────────────

/// A single expression in the flat expression pool.
///
/// Stored in `ProcHir.exprs`, referenced by `Id<HirExpr>`.
#[derive(Clone, Debug)]
pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: Ty,
    pub span: SimpleSpan,
}

#[derive(Clone, Debug)]
pub enum HirExprKind {
    /// A constant value — the result of constant folding.
    Const(Value),
    /// A name reference resolved to a binding definition.
    BindRef { name: lasso::Spur, id: Id<BindDef> },
    /// A regular procedure call: `callee(args...)`.
    Call {
        callee: Id<ProcDef>,
        args: Arc<[Id<HirExpr>]>,
    },
    /// A call to a known compiler intrinsic (device method).
    IntrinsicCall(IntrinsicCall),
    /// A field access on a composite value: `receiver.field`.
    FieldAccess {
        receiver: Id<HirExpr>,
        comp: Id<CompDef>,
        field: usize,
    },
    /// Composite construction: `new Type(args...)`.
    MakeComposite { ty: Ty, args: Arc<[Id<HirExpr>]> },
    /// A binary operation.
    Binary {
        op: BinaryOp,
        lhs: Id<HirExpr>,
        rhs: Id<HirExpr>,
    },
    /// A unary operation.
    Unary { op: UnaryOp, operand: Id<HirExpr> },
    /// An if-expression with optional else branch.
    If {
        cond: Id<HirExpr>,
        then: Id<HirExpr>,
        else_: Option<Id<HirExpr>>,
    },
    /// A braced block in expression position.
    Block(HirBlock),
}

// ── Top-level compilation output ──────────────────────────

/// The fully typed output of the type-checking pass.
pub struct HirProgram {
    /// All definitions — procs, composites, devices, bindings.
    pub store: DefStore,
    /// Typed bodies for every procedure in the store,
    /// indexed by `Id<ProcDef>`.
    pub proc_bodies: IdMap<ProcDef, HirProc>,
    /// The startup block's proc ID, if one exists.
    pub startup_proc: Option<Id<ProcDef>>,
    /// Typed init expressions for top-level `let x = new TypeName(args)` bindings,
    /// indexed by `Id<BindDef>`.
    pub init_bodies: IdMap<BindDef, super::value::InitBody>,
}

// ── Statement children helpers ────────────────────────────

impl IdVec<HirExpr> {
    pub(crate) fn for_children(&self, id: Id<HirExpr>, mut visit: impl FnMut(&Self, Id<HirExpr>)) {
        match &self[id].kind {
            HirExprKind::Call { callee: _, args } => {
                for arg in args.iter() {
                    visit(self, *arg);
                }
            }
            HirExprKind::FieldAccess {
                receiver,
                comp: _,
                field: _,
            } => {
                let receiver_id = *receiver;
                visit(self, receiver_id);
            }
            HirExprKind::MakeComposite { ty: _, args } => {
                for arg in args.iter() {
                    visit(self, *arg);
                }
            }
            HirExprKind::Binary { op: _, lhs, rhs } => {
                let lhs_id = *lhs;
                let rhs_id = *rhs;
                visit(self, lhs_id);
                visit(self, rhs_id);
            }
            HirExprKind::Unary { op: _, operand } => {
                let operand_id = *operand;
                visit(self, operand_id);
            }
            HirExprKind::If { cond, then, else_ } => {
                let cond_id = *cond;
                let then_id = *then;
                let else_id = *else_;
                visit(self, cond_id);
                visit(self, then_id);
                if let Some(else_id) = else_id {
                    visit(self, else_id);
                }
            }
            HirExprKind::IntrinsicCall(ic) => {
                match ic {
                    IntrinsicCall::TurnoutThrow { device }
                    | IntrinsicCall::TurnoutClose { device }
                    | IntrinsicCall::SignalRed { device }
                    | IntrinsicCall::SignalGreen { device }
                    | IntrinsicCall::SignalAmber { device }
                    | IntrinsicCall::SignalIsRed { device }
                    | IntrinsicCall::SignalIsGreen { device }
                    | IntrinsicCall::SignalIsAmber { device }
                    | IntrinsicCall::SensorWait { device }
                    | IntrinsicCall::SensorIsActive { device }
                    | IntrinsicCall::TurnoutIsClosed { device }
                    | IntrinsicCall::TurnoutIsThrown { device }
                    | IntrinsicCall::LocoStop { device }
                    | IntrinsicCall::SensorAt { device } => {
                        visit(self, *device);
                    }
                    IntrinsicCall::LocoForward { device, speed }
                    | IntrinsicCall::LocoReverse { device, speed }
                    | IntrinsicCall::LocoSetSpeed { device, speed } => {
                        visit(self, *device);
                        visit(self, *speed);
                    }
                    IntrinsicCall::LocoFunctionOn { device, n }
                    | IntrinsicCall::LocoFunctionOff { device, n } => {
                        visit(self, *device);
                        visit(self, *n);
                    }
                    IntrinsicCall::SensorAfter { device, ms } => {
                        visit(self, *device);
                        visit(self, *ms);
                    }
                }
            }
            HirExprKind::Block(hir_block) => {
                fn foreach(
                    stmts: &[HirStmt],
                    slf: &IdVec<HirExpr>,
                    v: &mut impl FnMut(&IdVec<HirExpr>, Id<HirExpr>),
                ) {
                    for stmt in stmts {
                        match stmt {
                            HirStmt::Expr(id) => v(slf, *id),
                            HirStmt::Block(b) => foreach(&b.stmts, &b.exprs, v),
                            HirStmt::Binding { value, .. } => v(slf, *value),
                            HirStmt::Launch { call } => v(slf, *call),
                            HirStmt::Fork { call } => v(slf, *call),
                            HirStmt::Send { loco, call } => {
                                v(slf, *loco);
                                v(slf, *call);
                            }
                        }
                    }
                }
                foreach(&hir_block.stmts, &hir_block.exprs, &mut visit);
            }
            _ => {}
        }
    }

    /// Visit immediate child expressions of `id` and invoke `visit` on each,
    /// with mutable access to the expression pool.
    pub(crate) fn for_children_mut(
        &mut self,
        id: Id<HirExpr>,
        mut visit: impl FnMut(&mut Self, Id<HirExpr>),
    ) {
        match &mut self[id].kind {
            HirExprKind::Call { callee: _, args } => {
                for arg in args.clone().iter() {
                    visit(self, *arg);
                }
            }
            HirExprKind::FieldAccess {
                receiver,
                comp: _,
                field: _,
            } => {
                let receiver_id = *receiver;
                visit(self, receiver_id);
            }
            HirExprKind::MakeComposite { ty: _, args } => {
                for arg in args.clone().iter() {
                    visit(self, *arg);
                }
            }
            HirExprKind::Binary { op: _, lhs, rhs } => {
                let lhs_id = *lhs;
                let rhs_id = *rhs;
                visit(self, lhs_id);
                visit(self, rhs_id);
            }
            HirExprKind::Unary { op: _, operand } => {
                let operand_id = *operand;
                visit(self, operand_id);
            }
            HirExprKind::If { cond, then, else_ } => {
                let cond_id = *cond;
                let then_id = *then;
                let else_id = *else_;
                visit(self, cond_id);
                visit(self, then_id);
                if let Some(else_id) = else_id {
                    visit(self, else_id);
                }
            }
            HirExprKind::IntrinsicCall(ic) => {
                // Collect IDs first to avoid borrow conflicts
                let ids: Vec<Id<HirExpr>> = match &ic {
                    IntrinsicCall::TurnoutThrow { device }
                    | IntrinsicCall::TurnoutClose { device }
                    | IntrinsicCall::SignalRed { device }
                    | IntrinsicCall::SignalGreen { device }
                    | IntrinsicCall::SignalAmber { device }
                    | IntrinsicCall::SignalIsRed { device }
                    | IntrinsicCall::SignalIsGreen { device }
                    | IntrinsicCall::SignalIsAmber { device }
                    | IntrinsicCall::SensorWait { device }
                    | IntrinsicCall::SensorIsActive { device }
                    | IntrinsicCall::TurnoutIsClosed { device }
                    | IntrinsicCall::TurnoutIsThrown { device }
                    | IntrinsicCall::LocoStop { device }
                    | IntrinsicCall::SensorAt { device } => {
                        vec![*device]
                    }
                    IntrinsicCall::LocoForward { device, speed }
                    | IntrinsicCall::LocoReverse { device, speed }
                    | IntrinsicCall::LocoSetSpeed { device, speed } => {
                        vec![*device, *speed]
                    }
                    IntrinsicCall::LocoFunctionOn { device, n }
                    | IntrinsicCall::LocoFunctionOff { device, n } => {
                        vec![*device, *n]
                    }
                    IntrinsicCall::SensorAfter { device, ms } => {
                        vec![*device, *ms]
                    }
                };
                for child_id in ids {
                    visit(self, child_id);
                }
            }
            _ => {}
        }
    }
}

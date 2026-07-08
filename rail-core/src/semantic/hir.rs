//! HIR (High-level Intermediate Representation) types for Rail.
//!
//! Produced by the type checker during type inference. Each expression,
//! statement, and block is lowered into an owned recursive representation
//! with types embedded directly rather than stored in a side table.

use chumsky::span::SimpleSpan;
use lasso::Spur;

use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::semantic::ir::{BindingTable, DefKind, ProcId, ProcTable};
use crate::semantic::type_check::Ty;

/// The HIR program — fully owned output of the type-checking pass.
///
/// Procedure definitions live in [`proc_table`](HirProgram::proc_table),
/// bindings in [`binding_table`](HirProgram::binding_table), and startup
/// blocks in [`startup_items`](HirProgram::startup_items).
/// Types are stored inline on each expression node rather than in a
/// separate type table.
#[derive(Debug, Clone)]
pub struct HirProgram<'tcx> {
    /// Procedure definitions (keyed by [`ProcId`](crate::semantic::ir::ProcId)).
    pub proc_table: ProcTable<'tcx>,
    /// Binding/let definitions (keyed by [`BindingId`](crate::semantic::ir::BindingId)).
    pub binding_table: BindingTable<'tcx>,
    /// Startup blocks.
    pub startup_items: Vec<HirItem<'tcx>>,
}

/// A top-level HIR item.
#[derive(Debug, Clone)]
pub enum HirItem<'tcx> {
    /// A startup block (`startup { ... }`).
    Startup(HirBlock<'tcx>),
}

#[derive(Debug, Clone)]
/// A braced block of HIR statements.
pub struct HirBlock<'tcx> {
    pub stmts: Vec<HirStmt<'tcx>>,
    pub span: SimpleSpan,
}

#[derive(Debug, Clone)]
/// A statement inside a block.
pub enum HirStmt<'tcx> {
    /// An expression used as a statement (its value is discarded).
    Expr(HirExpr<'tcx>),
    /// A nested braced block.
    Block(HirBlock<'tcx>),
    /// A `let name = value` binding.
    Binding {
        /// The bound name.
        name: Spur,
        /// The initializer expression.
        value: HirExpr<'tcx>,
        /// Source span of the binding.
        span: SimpleSpan,
    },
    /// A `launch proc(args)` statement — spawns a proc as a concurrent task.
    Launch {
        /// The callee expression.
        callee: HirExpr<'tcx>,
        /// The argument expressions.
        args: Vec<HirExpr<'tcx>>,
    },
    /// A `fork callee(args)` statement — spawns a proc/route/automation
    /// as a concurrent task sharing the current loco.
    Fork {
        /// The callee expression.
        callee: HirExpr<'tcx>,
        /// The argument expressions.
        args: Vec<HirExpr<'tcx>>,
    },
    /// A `send loco callee(args)` statement — spawns a proc/route/automation
    /// with a specific loco.
    Send {
        /// The loco expression.
        loco: HirExpr<'tcx>,
        /// The callee expression.
        callee: HirExpr<'tcx>,
        /// The argument expressions.
        args: Vec<HirExpr<'tcx>>,
    },
}

/// A single HIR expression with its type embedded directly.
#[derive(Debug, Clone)]
pub struct HirExpr<'tcx> {
    pub kind: HirExprKind<'tcx>,
    pub ty: Ty<'tcx>,
    pub span: SimpleSpan,
}

/// The kind of a HIR expression.
#[derive(Debug, Clone)]
pub enum HirExprKind<'tcx> {
    /// A literal value.
    Lit(Literal),
    /// A name reference: the definition it resolves to (typed) and
    /// the original interned name for downstream phases.
    Path(DefKind, Spur),
    /// A binary operation with two operand expressions.
    Binary {
        op: BinaryOp,
        lhs: Box<HirExpr<'tcx>>,
        rhs: Box<HirExpr<'tcx>>,
    },
    /// A unary operation with one operand expression.
    Unary {
        op: UnaryOp,
        operand: Box<HirExpr<'tcx>>,
    },
    /// An if-expression with optional else branch.
    If {
        cond: Box<HirExpr<'tcx>>,
        then: Box<HirExpr<'tcx>>,
        else_: Option<Box<HirExpr<'tcx>>>,
    },
    /// A braced block in expression position.
    Block(HirBlock<'tcx>),
    /// A function call.
    Call {
        callee: Box<HirExpr<'tcx>>,
        args: Vec<HirExpr<'tcx>>,
    },
    /// A method call.
    MethodCall {
        callee: Box<HirExpr<'tcx>>,
        method: Spur,
        /// The [`ProcId`] of the resolved method procedure.
        method_id: ProcId,
        args: Vec<HirExpr<'tcx>>,
    },
    /// A field access.
    Field {
        receiver: Box<HirExpr<'tcx>>,
        name: Spur,
    },
    /// A parenthesized expression.
    Paren(Box<HirExpr<'tcx>>),
    /// Composite construction (`new Type(args)`).
    MakeComposite {
        /// The composite type being constructed.
        ty: Ty<'tcx>,
        /// Arguments in positional order.
        args: Vec<HirExpr<'tcx>>,
    },
}

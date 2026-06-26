//! Type definitions for the Mid-level Intermediate Representation (MIR).
//!
//! These types define the core MIR data structures used by the lowering
//! phase and optimization passes. The lowering logic lives in [`super::mir`].

use std::collections::HashMap;

use lasso::Spur;
use slotmap::SlotMap;
use slotmap::new_key_type;

use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::semantic::ir::ProcId;
use crate::semantic::type_check::Ty;

/// A typed identifier for a temporary value in MIR.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TempId(pub u32);

/// A value that an instruction can operate on.
#[derive(Debug, Clone)]
pub enum Value<'tcx> {
    /// A compile-time constant.
    Const(Literal),
    /// A reference to a previously defined temporary with its type.
    Temp(TempId, Ty<'tcx>),
}

/// A MIR operation.
#[derive(Debug, Clone)]
pub enum Op<'tcx> {
    /// `dst = lhs op rhs`
    Binary {
        op: BinaryOp,
        lhs: Value<'tcx>,
        rhs: Value<'tcx>,
    },
    /// `dst = op operand`
    Unary { op: UnaryOp, operand: Value<'tcx> },
    /// `dst = callee(args...)`
    Call {
        callee: ProcId,
        args: Vec<Value<'tcx>>,
    },
    /// `dst = receiver.method(args...)`
    MethodCall {
        receiver: Value<'tcx>,
        method: Spur,
        args: Vec<Value<'tcx>>,
    },
    /// `dst = receiver.field`
    Field { receiver: Value<'tcx>, name: Spur },
    /// Copy a value (for paths/bindings).
    Copy(Value<'tcx>),
    /// Construct a composite value with positional arguments.
    MakeComposite {
        /// The composite type being constructed.
        ty: Ty<'tcx>,
        /// Arguments in positional order (must match the composite's field types).
        args: Vec<Value<'tcx>>,
    },
}

/// A single MIR instruction: computes `op` and stores the result in `dst`.
#[derive(Debug, Clone)]
pub struct Instruction<'tcx> {
    pub dst: TempId,
    pub op: Op<'tcx>,
}

/// How a basic block terminates.
#[derive(Debug, Clone)]
pub enum Terminator<'tcx> {
    /// Return from the procedure, optionally carrying the return value.
    Return(Option<Value<'tcx>>),
    /// Unconditional jump to another block.
    Jump(BlockId),
    /// Conditional branch: if cond is true, go to `then_block`, else `else_block`.
    Branch {
        cond: TempId,
        then_block: BlockId,
        else_block: BlockId,
    },
}

new_key_type! {
    /// Key for identifying a basic block within a CFG.
    pub struct BlockId;
}

/// A single basic block: a linear sequence of instructions followed by a terminator.
#[derive(Debug, Clone)]
pub struct BasicBlock<'tcx> {
    pub instructions: Vec<Instruction<'tcx>>,
    pub terminator: Terminator<'tcx>,
}

/// Control-flow graph for a single procedure.
#[derive(Debug, Clone)]
pub struct Cfg<'tcx> {
    pub entry_block: BlockId,
    pub blocks: SlotMap<BlockId, BasicBlock<'tcx>>,
    pub ret_ty: Option<Ty<'tcx>>,
}

/// The full MIR program: one `Cfg` per procedure, plus an optional startup CFG.
#[derive(Debug, Clone)]
pub struct MirProgram<'tcx> {
    /// Map from typed `ProcId` to its CFG.
    pub procs: HashMap<ProcId, Cfg<'tcx>>,
    /// Map from `ProcId` to the procedure name (for display/debug and
    /// entry-point detection).
    pub proc_names: HashMap<ProcId, Spur>,
    /// Optional startup CFG.
    pub startup: Option<Cfg<'tcx>>,
}

/// Errors that can occur during MIR lowering.
#[derive(Debug)]
pub enum LowerError {
    /// A name reference could not be resolved to a local binding.
    UnresolvedName(Spur),
    /// An indirect call (callee is not a direct path) was encountered.
    IndirectCall,
}

impl std::fmt::Display for LowerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LowerError::UnresolvedName(name) => {
                write!(
                    f,
                    "unresolved name `{}` in MIR lowering",
                    crate::interner::resolve(*name)
                )
            }
            LowerError::IndirectCall => {
                write!(f, "indirect calls not supported in MIR lowering")
            }
        }
    }
}

impl std::error::Error for LowerError {}

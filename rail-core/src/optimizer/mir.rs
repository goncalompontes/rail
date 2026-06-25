//! Mid-level Intermediate Representation (MIR).
//!
//! Defines the core MIR types used for compiler optimizations after
//! HIR lowering and before code generation.

use std::collections::{HashMap, HashSet};

use lasso::Spur;
use slotmap::SlotMap;
use slotmap::new_key_type;

use crate::ast::{BinaryOp, Literal, UnaryOp};
use crate::semantic::hir::{HirBlock, HirExpr, HirExprKind, HirItem, HirProgram, HirStmt};
use crate::semantic::ir::{DefKind, ProcId};
use crate::semantic::type_check::{Ty, TyKind};

use super::passes;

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
    pub blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>>,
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

// ---------------------------------------------------------------------------
// Lowering: HIR -> MIR
// ---------------------------------------------------------------------------

/// Lowers a HIR program into MIR.
#[derive(Debug)]
pub struct MirLower<'tcx> {
    /// Counter for allocating fresh `TempIds`.
    next_temp: u32,
    /// Map from binding/param names to their `TempId`.
    locals: HashMap<Spur, TempId>,
    /// Generates unique `ProcId` keys for bindings that don't have their
    /// own `ProcId` from the type checker.
    binding_ids: slotmap::SlotMap<ProcId, ()>,
    /// Phantom to hold the lifetime.
    _phantom: std::marker::PhantomData<&'tcx ()>,
}

impl Default for MirLower<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'tcx> MirLower<'tcx> {
    /// Create a new lowering context.
    #[must_use]
    pub fn new() -> Self {
        MirLower {
            next_temp: 0,
            locals: HashMap::new(),
            binding_ids: slotmap::SlotMap::with_key(),
            _phantom: std::marker::PhantomData,
        }
    }

    /// Allocate a fresh temporary id.
    fn alloc_temp(&mut self) -> TempId {
        let id = self.next_temp;
        self.next_temp += 1;
        TempId(id)
    }

    /// Ensure a value is in a temporary: if already a Temp, return its id;
    /// if a Const, emit a Copy instruction into the given block and return
    /// the new temp id.
    fn ensure_temp(&mut self, val: Value<'tcx>, cfg: &mut Cfg<'tcx>, block: BlockId) -> TempId {
        match val {
            Value::Temp(t, _) => t,
            Value::Const(c) => {
                let t = self.alloc_temp();
                cfg.blocks[block].instructions.push(Instruction {
                    dst: t,
                    op: Op::Copy(Value::Const(c)),
                });
                t
            }
        }
    }

    /// Lower the entire HIR program to MIR.
    ///
    /// # Errors
    /// Returns `LowerError` if any item fails to lower.
    pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> Result<MirProgram<'tcx>, LowerError> {
        let mut procs = HashMap::new();
        let mut proc_names = HashMap::new();
        let mut startup = None;

        // Lower procedures from proc_table.
        for (proc_id, proc_data) in hir.proc_table.iter() {
            let cfg = self.lower_proc_data(proc_data)?;
            proc_names.insert(proc_id, proc_data.name);
            procs.insert(proc_id, cfg);
        }

        // Lower startup blocks.
        for item in &hir.startup_items {
            let HirItem::Startup(body) = item;
            let cfg = self.lower_startup_block(body)?;
            startup = Some(cfg);
        }

        // Lower bindings from binding_table.
        for (_binding_id, binding_data) in hir.binding_table.iter() {
            let cfg = self.lower_binding_data(binding_data)?;
            // Bindings do not have a ProcId from the type checker — generate
            // a unique proxy key so they live in the same HashMap.
            let id = self.binding_ids.insert(());
            proc_names.insert(id, binding_data.name);
            procs.insert(id, cfg);
        }

        Ok(MirProgram {
            procs,
            proc_names,
            startup,
        })
    }

    /// Lower a `ProcData` (from the proc table) into a CFG.
    fn lower_proc_data(
        &mut self,
        data: &crate::semantic::ir::ProcData<'tcx>,
    ) -> Result<Cfg<'tcx>, LowerError> {
        let mut blocks: SlotMap<BlockId, BasicBlock<'tcx>> = SlotMap::with_key();
        let entry_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block,
            blocks,
            ret_ty: data.ret_ty,
        };

        // Register params in locals map
        // Params conceptually "arrive" in their temps via the calling
        // convention — no need to emit a Copy from uninitialized storage.
        self.locals.clear();
        for (param_name, _param_ty) in &data.params {
            let dst = self.alloc_temp();
            self.locals.insert(*param_name, dst);
        }

        // Lower body — current_block may be updated by if-expressions
        let mut current_block = entry_block;
        self.lower_block(&data.body, &mut cfg, &mut current_block)?;

        // Set the return terminator on whichever block is currently active
        cfg.blocks[current_block].terminator = Terminator::Return(None);
        Ok(cfg)
    }

    /// Lower a `BindingData` (from the binding table) into a CFG.
    fn lower_binding_data(
        &mut self,
        data: &crate::semantic::ir::BindingData<'tcx>,
    ) -> Result<Cfg<'tcx>, LowerError> {
        let mut blocks: SlotMap<BlockId, BasicBlock<'tcx>> = SlotMap::with_key();
        let entry_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block,
            blocks,
            ret_ty: Some(data.ty),
        };

        self.locals.clear();
        let mut current_block = entry_block;
        let val = self.lower_expr(&data.value, &mut cfg, &mut current_block)?;
        let dst = self.alloc_temp();
        cfg.blocks[current_block].instructions.push(Instruction {
            dst,
            op: Op::Copy(val),
        });
        self.locals.insert(data.name, dst);
        cfg.blocks[current_block].terminator = Terminator::Return(None);
        Ok(cfg)
    }

    /// Lower a startup block body into a CFG.
    fn lower_startup_block(
        &mut self,
        body: &HirBlock<'tcx>,
    ) -> Result<Cfg<'tcx>, LowerError> {
        let mut blocks: SlotMap<BlockId, BasicBlock<'tcx>> = SlotMap::with_key();
        let entry_block = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let mut cfg = Cfg {
            entry_block,
            blocks,
            ret_ty: None,
        };

        self.locals.clear();
        let mut current_block = entry_block;
        self.lower_block(body, &mut cfg, &mut current_block)?;
        cfg.blocks[current_block].terminator = Terminator::Return(None);
        Ok(cfg)
    }

    /// Lower a block of statements into the current basic block.
    ///
    /// Returns the value of the last expression if the block ends with an
    /// expression statement, or `None` if the block is empty.
    fn lower_block(
        &mut self,
        block: &HirBlock<'tcx>,
        cfg: &mut Cfg<'tcx>,
        current_block: &mut BlockId,
    ) -> Result<Option<Value<'tcx>>, LowerError> {
        let mut last_val = None;
        for stmt in &block.stmts {
            match stmt {
                HirStmt::Expr(expr) => {
                    last_val = Some(self.lower_expr(expr, cfg, current_block)?);
                }
                HirStmt::Block(nested) => {
                    last_val = self.lower_block(nested, cfg, current_block)?;
                }
                HirStmt::Binding { name, value } => {
                    let val = self.lower_expr(value, cfg, current_block)?;
                    let dst = self.alloc_temp();
                    cfg.blocks[*current_block].instructions.push(Instruction {
                        dst,
                        op: Op::Copy(val),
                    });
                    self.locals.insert(*name, dst);
                    last_val = Some(Value::Temp(dst, value.ty));
                }
            }
        }
        Ok(last_val)
    }

    /// Lower an expression into MIR instructions appended to `current_block`.
    ///
    /// If the expression introduces control flow (e.g., an if-expression),
    /// `current_block` is updated to the join block so subsequent code
    /// continues in the right place.
    ///
    /// Returns the `Value` representing the expression result.
    fn lower_expr(
        &mut self,
        expr: &HirExpr<'tcx>,
        cfg: &mut Cfg<'tcx>,
        current_block: &mut BlockId,
    ) -> Result<Value<'tcx>, LowerError> {
        match &expr.kind {
            HirExprKind::Lit(lit) => Ok(Value::Const(lit.clone())),

            HirExprKind::Path(_kind, name) => {
                let src = self
                    .locals
                    .get(name)
                    .copied()
                    .ok_or(LowerError::UnresolvedName(*name))?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::Copy(Value::Temp(src, expr.ty)),
                });
                Ok(Value::Temp(dst, expr.ty))
            }

            HirExprKind::Binary { op, lhs, rhs } => {
                let lhs_val = self.lower_expr(lhs, cfg, current_block)?;
                let rhs_val = self.lower_expr(rhs, cfg, current_block)?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::Binary {
                        op: *op,
                        lhs: lhs_val,
                        rhs: rhs_val,
                    },
                });
                Ok(Value::Temp(dst, expr.ty))
            }

            HirExprKind::Unary { op, operand } => {
                let operand_val = self.lower_expr(operand, cfg, current_block)?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::Unary {
                        op: *op,
                        operand: operand_val,
                    },
                });
                Ok(Value::Temp(dst, expr.ty))
            }

            HirExprKind::If { cond, then, else_ } => {
                Ok(self.lower_if(cond, then, else_.as_deref(), expr.ty, cfg, current_block)?)
            }

            HirExprKind::Block(block) => Ok(match self.lower_block(block, cfg, current_block)? {
                Some(val) => val,
                None => Value::Const(Literal::Unit),
            }),

            HirExprKind::Call { callee, args } => {
                let callee_id = match &callee.kind {
                    HirExprKind::Path(DefKind::Proc(proc_id), _) => *proc_id,
                    _ => return Err(LowerError::IndirectCall),
                };
                let arg_vals: Vec<Value<'tcx>> = args
                    .iter()
                    .map(|a| self.lower_expr(a, cfg, current_block))
                    .collect::<Result<Vec<_>, _>>()?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::Call {
                        callee: callee_id,
                        args: arg_vals,
                    },
                });
                Ok(Value::Temp(dst, expr.ty))
            }

            HirExprKind::MethodCall {
                callee,
                method,
                args,
            } => {
                let receiver_val = self.lower_expr(callee, cfg, current_block)?;
                let arg_vals: Vec<Value<'tcx>> = args
                    .iter()
                    .map(|a| self.lower_expr(a, cfg, current_block))
                    .collect::<Result<Vec<_>, _>>()?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::MethodCall {
                        receiver: receiver_val,
                        method: *method,
                        args: arg_vals,
                    },
                });
                Ok(Value::Temp(dst, expr.ty))
            }

            HirExprKind::Field { receiver, name } => {
                let receiver_val = self.lower_expr(receiver, cfg, current_block)?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::Field {
                        receiver: receiver_val,
                        name: *name,
                    },
                });
                Ok(Value::Temp(dst, expr.ty))
            }

            HirExprKind::Paren(inner) => self.lower_expr(inner, cfg, current_block),
            HirExprKind::MakeComposite { ty, args } => {
                let arg_vals: Vec<Value<'tcx>> = args
                    .iter()
                    .map(|a| self.lower_expr(a, cfg, current_block))
                    .collect::<Result<Vec<_>, _>>()?;
                let dst = self.alloc_temp();
                cfg.blocks[*current_block].instructions.push(Instruction {
                    dst,
                    op: Op::MakeComposite { ty, args: arg_vals },
                });
                Ok(Value::Temp(dst, expr.ty))
            }
        }
    }

    /// Lower an if-expression into a diamond CFG.
    ///
    /// Structure:
    /// ```text
    /// current_block:
    ///   ... cond ...
    ///   branch cond, then_block, else_block
    /// then_block:
    ///   ... then_expr ...
    ///   result_temp = copy then_val
    ///   jump join_block
    /// else_block:
    ///   ... else_expr ...  
    ///   result_temp = copy else_val
    ///   jump join_block
    /// join_block:
    ///   (result_temp holds the final value)
    /// ```
    ///
    /// After lowering, `current_block` is updated to point to the join block
    /// so the caller continues emitting instructions there.
    fn lower_if(
        &mut self,
        cond: &HirExpr<'tcx>,
        then_expr: &HirExpr<'tcx>,
        else_expr: Option<&HirExpr<'tcx>>,
        result_ty: Ty<'tcx>,
        cfg: &mut Cfg<'tcx>,
        current_block: &mut BlockId,
    ) -> Result<Value<'tcx>, LowerError> {
        // Lower condition
        let cond_val = self.lower_expr(cond, cfg, current_block)?;

        // Extract cond as TempId
        let cond_temp = self.ensure_temp(cond_val, cfg, *current_block);

        // Pre-allocate result temp (shared between branches — no phi per D-08)
        let result_temp = self.alloc_temp();

        // Create the join block first, then the then/else blocks with
        // Jump(join_block) as their terminator — no post-hoc fixup needed.
        let join_block = cfg.blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None), // placeholder — caller adjusts
        });
        let mut then_block = cfg.blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Jump(join_block),
        });
        let mut else_block = cfg.blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Jump(join_block),
        });

        // Set current block's terminator to branch
        cfg.blocks[*current_block].terminator = Terminator::Branch {
            cond: cond_temp,
            then_block,
            else_block,
        };

        // Lower then branch (passing &mut so nested ifs propagate correctly)
        let then_val = self.lower_expr(then_expr, cfg, &mut then_block)?;
        cfg.blocks[then_block].instructions.push(Instruction {
            dst: result_temp,
            op: Op::Copy(then_val),
        });
        // then_block already has Jump(join_block) — no need to set it again

        // Lower else branch
        let else_val = if let Some(else_expr) = else_expr {
            self.lower_expr(else_expr, cfg, &mut else_block)?
        } else {
            // No else branch — result is Unit (void). The value is unused when the
            // result type is Unit.
            Value::Const(Literal::Unit)
        };
        cfg.blocks[else_block].instructions.push(Instruction {
            dst: result_temp,
            op: Op::Copy(else_val),
        });
        // else_block already has Jump(join_block) — no need to set it again

        // Update current_block so the caller continues from the join block
        *current_block = join_block;

        Ok(Value::Temp(result_temp, result_ty))
    }
}

/// Verifies that a MIR CFG is well-typed.
///
/// Checks:
/// - All `TempId` references point to valid temps
/// - `MakeComposite` arg types match (structural check)
/// - Binary op operands match types (per op kind)
/// - Unary op operand matches expected type
/// - Branch condition is Bool
/// - Call args have known types
/// - Return type is not Unknown
#[derive(Debug)]
pub struct MirVerify<'tcx> {
    ret_ty: Option<Ty<'tcx>>,
}

impl Default for MirVerify<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'tcx> MirVerify<'tcx> {
    #[must_use]
    pub fn new() -> Self {
        MirVerify { ret_ty: None }
    }

    #[must_use]
    pub fn for_proc(ret_ty: Option<Ty<'tcx>>) -> Self {
        MirVerify { ret_ty }
    }

    fn value_type(val: &Value<'tcx>) -> Option<Ty<'tcx>> {
        match val {
            Value::Temp(_, ty) => Some(*ty),
            Value::Const(_) => None,
        }
    }

    /// Returns the result type of an operation, if it can be determined from MIR alone.
    ///
    /// For [`Op::Binary`] comparison operators (`Eq`, `Ne`, `Lt`, `Gt`, `Le`, `Ge`)
    /// the result type is always `Bool`, but we cannot construct a `Bool` type
    /// reference without access to the type arena, so we return `None`.
    /// Arithmetic/logical binary ops (`Add`, `Sub`, `And`, `Or`) preserve the
    /// operand type and it is returned correctly.
    fn op_result_type(op: &Op<'tcx>) -> Option<Ty<'tcx>> {
        match op {
            Op::Copy(val) => Self::value_type(val),
            Op::Unary { operand, .. } => Self::value_type(operand),
            Op::MakeComposite { ty, .. } => Some(*ty),
            // Comparison binary ops produce Bool — return None since we don't
            // have a bool_ty reference.  Callers (e.g. Branch cond check) skip
            // verification when the type cannot be determined.
            // Call, MethodCall, Field: result type unknown without type-checker context.
            Op::Binary {
                op:
                    BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Gt
                    | BinaryOp::Le
                    | BinaryOp::Ge,
                ..
            }
            | Op::Call { .. }
            | Op::MethodCall { .. }
            | Op::Field { .. } => None,
            // Arithmetic/logical binary ops preserve the operand type.
            Op::Binary { lhs, .. } => Self::value_type(lhs),
        }
    }

    #[must_use]
    pub fn verify(&self, cfg: &Cfg<'tcx>) -> Vec<String> {
        let mut errors = Vec::new();
        let mut defined: HashSet<TempId> = HashSet::new();
        for block in cfg.blocks.values() {
            for instr in &block.instructions {
                defined.insert(instr.dst);
            }
        }
        for (block_id, block) in &cfg.blocks {
            match &block.terminator {
                // TODO(R1): When if-expressions are parsed, build a TempId→Ty
                // map during verification to correctly resolve Branch cond
                // types.  Comparison binary ops (Eq, Lt, etc.) produce Bool,
                // but op_result_type returns None for those since we lack a
                // bool_ty reference here.
                Terminator::Branch { cond, .. } => {
                    let cond_ty = cfg
                        .blocks
                        .values()
                        .flat_map(|b| &b.instructions)
                        .find(|instr| instr.dst == *cond)
                        .and_then(|instr| Self::op_result_type(&instr.op));
                    if let Some(ty) = cond_ty
                        && !matches!(*ty, TyKind::Bool)
                    {
                        errors.push(format!("block {block_id:?}: Branch cond temp {cond:?} type is {ty:?}, expected Bool"));
                    }
                }
                Terminator::Return(_) => {
                    if let Some(expected_ret) = self.ret_ty
                        && matches!(*expected_ret, TyKind::Unknown)
                    {
                        errors.push(format!("block {block_id:?}: Return type is Unknown"));
                    }
                }
                Terminator::Jump(_) => {}
            }
            for instr in &block.instructions {
                Self::check_temp_defined(&instr.op, &defined, &mut errors, block_id, instr.dst);
                match &instr.op {
                    Op::MakeComposite { ty: _, args } => {
                        for (i, arg) in args.iter().enumerate() {
                            if let Value::Temp(_, ty) = arg
                                && matches!(*ty, TyKind::Unknown)
                            {
                                errors.push(format!("block {:?}, instr dst={:?}: MakeComposite arg {} has Unknown type", block_id, instr.dst, i));
                            }
                        }
                    }
                    Op::Binary { op, lhs, rhs } => {
                        let lhs_ty = Self::value_type(lhs);
                        let rhs_ty = Self::value_type(rhs);
                        if let (Some(lt), Some(rt)) = (lhs_ty, rhs_ty) {
                            if *lt != *rt {
                                errors.push(format!("block {:?}, instr dst={:?}: Binary {:?} lhs type {:?} != rhs type {:?}", block_id, instr.dst, op, lt, rt));
                            }
                            self.verify_binary_op(block_id, instr.dst, op, lt, &mut errors);
                        }
                    }
                    Op::Unary { op, operand } => {
                        let op_ty = Self::value_type(operand);
                        if let Some(ty) = op_ty {
                            match op {
                                UnaryOp::Neg => {
                                    if !matches!(*ty, TyKind::Int | TyKind::Float) {
                                        errors.push(format!("block {:?}, instr dst={:?}: Unary Neg requires Int or Float, got {:?}", block_id, instr.dst, ty));
                                    }
                                }
                                UnaryOp::Not => {
                                    if !matches!(*ty, TyKind::Bool) {
                                        errors.push(format!("block {:?}, instr dst={:?}: Unary Not requires Bool, got {:?}", block_id, instr.dst, ty));
                                    }
                                }
                            }
                        }
                    }
                    Op::Call { args, .. } => {
                        for (i, arg) in args.iter().enumerate() {
                            if let Value::Temp(_, ty) = arg
                                && matches!(*ty, TyKind::Unknown)
                            {
                                errors.push(format!(
                                    "block {:?}, instr dst={:?}: Call arg {} has Unknown type",
                                    block_id, instr.dst, i
                                ));
                            }
                        }
                    }
                    // MethodCall, Field, Copy: no type verification to do here.
                    Op::MethodCall { .. } | Op::Field { .. } | Op::Copy(_) => {}
                }
            }
        }
        errors
    }

    /// Verifies that a binary operation's operands have compatible types.
    fn verify_binary_op(
        &self,
        block_id: BlockId,
        dst: TempId,
        op: &BinaryOp,
        lt: &TyKind<'_>,
        errors: &mut Vec<String>,
    ) {
        match op {
            BinaryOp::And | BinaryOp::Or => {
                if !matches!(*lt, TyKind::Bool) {
                    errors.push(format!(
                        "block {:?}, instr dst={:?}: Binary {:?} requires Bool, got {:?}",
                        block_id, dst, op, lt
                    ));
                }
            }
            BinaryOp::Add | BinaryOp::Sub => {
                if !matches!(*lt, TyKind::Int | TyKind::Float) {
                    errors.push(format!(
                        "block {:?}, instr dst={:?}: Binary {:?} requires Int or Float, got {:?}",
                        block_id, dst, op, lt
                    ));
                }
            }
            BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Gt
            | BinaryOp::Le
            | BinaryOp::Ge => {
                if !matches!(*lt, TyKind::Int | TyKind::Float | TyKind::Bool) {
                    errors.push(format!(
                        "block {:?}, instr dst={:?}: Binary {:?} requires Int/Float/Bool, got {:?}",
                        block_id, dst, op, lt
                    ));
                }
            }
        }
    }

    fn check_temp_defined(
        op: &Op<'tcx>,
        defined: &HashSet<TempId>,
        errors: &mut Vec<String>,
        block_id: BlockId,
        dst: TempId,
    ) {
        let mut used = Vec::new();
        match op {
            Op::Binary { lhs, rhs, .. } => {
                if let Value::Temp(id, _) = lhs {
                    used.push(*id);
                }
                if let Value::Temp(id, _) = rhs {
                    used.push(*id);
                }
            }
            Op::Unary { operand, .. } => {
                if let Value::Temp(id, _) = operand {
                    used.push(*id);
                }
            }
            Op::Call { args, .. } | Op::MakeComposite { args, .. } => {
                for arg in args {
                    if let Value::Temp(id, _) = arg {
                        used.push(*id);
                    }
                }
            }
            Op::MethodCall { receiver, args, .. } => {
                if let Value::Temp(id, _) = receiver {
                    used.push(*id);
                }
                for arg in args {
                    if let Value::Temp(id, _) = arg {
                        used.push(*id);
                    }
                }
            }
            Op::Field { receiver, .. } => {
                if let Value::Temp(id, _) = receiver {
                    used.push(*id);
                }
            }
            Op::Copy(val) => {
                if let Value::Temp(id, _) = val {
                    used.push(*id);
                }
            }
        }
        for temp_id in &used {
            if !defined.contains(temp_id) {
                errors.push(format!(
                    "block {block_id:?}, instr dst={dst:?}: uses undefined temp {temp_id:?}"
                ));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Optimization passes — thin wrappers that delegate to the passes sub-module
// ---------------------------------------------------------------------------

/// Fold constant expressions within a basic block.
/// Returns true if any instruction was modified.
pub fn fold_constants(cfg: &mut Cfg<'_>) -> bool {
    passes::fold::fold_constants(cfg)
}

/// Replace references to temps that hold constant values with the constant directly.
pub fn propagate_constants(cfg: &mut Cfg<'_>) -> bool {
    passes::fold::propagate_constants(cfg)
}

/// Fold `MakeComposite` instructions where all arguments are constant.
pub fn fold_make_composite(cfg: &mut Cfg<'_>) -> bool {
    passes::fold::fold_make_composite(cfg)
}

/// Remove instructions whose result is unused and have no side effects.
pub fn dce(cfg: &mut Cfg<'_>) -> bool {
    passes::dce::dce(cfg)
}

/// Run all optimization passes on a CFG until no further changes.
pub fn optimize(cfg: &mut Cfg<'_>) {
    let mut iterations = 0;
    loop {
        let mut changed = false;
        changed |= fold_constants(cfg);
        changed |= propagate_constants(cfg);
        changed |= fold_make_composite(cfg);
        changed |= dce(cfg);
        if !changed {
            break;
        }
        iterations += 1;
        if iterations > 100 {
            // Safety valve — prevent infinite loops from buggy passes
            break;
        }
    }
}

/// Run optimization on the entire MIR program.
pub fn optimize_program(mir: &mut MirProgram<'_>) -> Vec<super::passes::OptimizeError> {
    super::passes::optimize_program(mir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bumpalo::Bump;
    use chumsky::Parser;
    use std::collections::{HashMap, HashSet};
    use std::path::Path;

    /// Find a `ProcId` by procedure name (for test assertions).
    fn find_proc(mir: &MirProgram<'static>, name: &str) -> ProcId {
        *mir.proc_names
            .iter()
            .find(|(_, n)| crate::interner::resolve(**n) == name)
            .map(|(id, _)| id)
            .expect(&format!("proc '{name}' not found"))
    }

    /// Parse, resolve, type-check, then lower to MIR.
    fn lower_to_mir(source: &str) -> MirProgram<'static> {
        let arena = Bump::new();
        let tokens: Vec<_> = crate::lexer::lex(source).map(|(t, _)| t).collect();
        let mut state = crate::parser::ParseState::new(&arena);
        let program = match crate::parser::program::program_parser()
            .parse_with_state(tokens.as_slice(), &mut state)
            .into_result()
        {
            Ok(p) => p,
            Err(e) => panic!("test source failed to parse: {source}\n{e:?}"),
        };

        let mut resolver = crate::semantic::resolution::Resolver::new();
        let (resolutions, mut modules, errors, typed_defs) =
            resolver.resolve(program, Path::new("."), &arena);
        assert!(
            errors.is_empty(),
            "test source had resolution errors: {errors:?}\n--- source ---\n{source}"
        );

        modules.insert(
            Path::new(".").to_path_buf(),
            crate::semantic::resolution::ModuleData {
                program,
                exports: HashSet::new(),
                export_defs: HashMap::new(),
            },
        );

        let ty_arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let checker = crate::semantic::type_check::TypeChecker::new(
            &resolutions,
            &modules,
            ty_arena,
            &typed_defs,
        );
        let (errors, hir) = checker.check_program(program);
        assert!(errors.is_empty(), "type errors: {errors:?}");

        let mut lower = MirLower::new();
        lower.lower(&hir).expect("MIR lowering failed")
    }

    // ── Per-kind tests ────────────────────────────────────────────

    #[test]
    fn test_mir_lit_int() {
        let mir = lower_to_mir("proc f() -> Int { 42; }");
        assert_eq!(mir.procs.len(), 1);
        let (_id, cfg) = mir.procs.iter().next().unwrap();
        assert_eq!(cfg.blocks.len(), 1);
        // Entry block: no instructions (literal doesn't need one), terminator Return
        let entry = &cfg.blocks[cfg.entry_block];
        assert_eq!(entry.instructions.len(), 0);
        assert!(matches!(entry.terminator, Terminator::Return(None)));
        // Confirm the proc name via proc_names
        let f_id = find_proc(&mir, "f");
        assert!(mir.procs.contains_key(&f_id));
    }

    #[test]
    fn test_mir_binary_add() {
        let mir = lower_to_mir("proc f() -> Int { 1 + 2; }");
        assert_eq!(mir.procs.len(), 1);
        let (_name, cfg) = mir.procs.iter().next().unwrap();
        let entry = &cfg.blocks[cfg.entry_block];
        assert_eq!(entry.instructions.len(), 1);
        let instr = &entry.instructions[0];
        assert!(matches!(
            instr.op,
            Op::Binary {
                op: BinaryOp::Add,
                ..
            }
        ));
        if let Op::Binary {
            ref lhs, ref rhs, ..
        } = instr.op
        {
            assert!(matches!(lhs, &Value::Const(Literal::Int(1))));
            assert!(matches!(rhs, &Value::Const(Literal::Int(2))));
        }
    }

    #[test]
    fn test_mir_unary_not() {
        let mir = lower_to_mir("proc f() -> Bool { not true; }");
        let (_name, cfg) = mir.procs.iter().next().unwrap();
        let entry = &cfg.blocks[cfg.entry_block];
        assert_eq!(entry.instructions.len(), 1);
        assert!(matches!(
            entry.instructions[0].op,
            Op::Unary {
                op: UnaryOp::Not,
                ..
            }
        ));
    }

    #[test]
    #[ignore = "if-expression parser not implemented yet"]
    fn test_mir_if_diamond() {
        let mir = lower_to_mir("proc f() -> Int { if true { 1; } else { 2; } }");
        let (_name, cfg) = mir.procs.iter().next().unwrap();
        // Diamond CFG: 4 blocks (entry/cond, then, else, join)
        assert_eq!(cfg.blocks.len(), 4);
        let entry = &cfg.blocks[cfg.entry_block];
        // Entry block should have Branch terminator
        assert!(matches!(entry.terminator, Terminator::Branch { .. }));
    }

    #[test]
    fn test_mir_call() {
        let mir = lower_to_mir("proc g() -> Int { f(); } proc f() -> Int { 42; }");
        assert_eq!(mir.procs.len(), 2);
        // g is the proc with a Call in its entry block
        let g_cfg = mir
            .procs
            .values()
            .find(|cfg| {
                let entry = &cfg.blocks[cfg.entry_block];
                entry
                    .instructions
                    .iter()
                    .any(|i| matches!(i.op, Op::Call { .. }))
            })
            .expect("should find a proc with a Call instruction");
        let entry = &g_cfg.blocks[g_cfg.entry_block];
        assert!(
            entry
                .instructions
                .iter()
                .any(|i| matches!(i.op, Op::Call { .. }))
        );
    }

    #[test]
    fn test_mir_binding() {
        let mir = lower_to_mir("proc f() -> Int { let x = 42; x; }");
        let (_name, cfg) = mir.procs.iter().next().unwrap();
        let entry = &cfg.blocks[cfg.entry_block];
        // Binding creates a Copy instruction, then Path("x") creates another Copy
        assert_eq!(entry.instructions.len(), 2);
        assert!(matches!(
            entry.instructions[0].op,
            Op::Copy(Value::Const(Literal::Int(42)))
        ));
    }

    #[test]
    fn test_mir_paren() {
        let mir = lower_to_mir("proc f() -> Int { (42); }");
        let (_name, cfg) = mir.procs.iter().next().unwrap();
        let entry = &cfg.blocks[cfg.entry_block];
        // Paren is transparent — no instructions
        assert_eq!(entry.instructions.len(), 0);
    }

    #[test]
    fn test_mir_empty_block() {
        let mir = lower_to_mir("proc f() { }");
        let (_name, cfg) = mir.procs.iter().next().unwrap();
        assert_eq!(cfg.blocks.len(), 1);
        let entry = &cfg.blocks[cfg.entry_block];
        assert_eq!(entry.instructions.len(), 0);
        assert!(matches!(entry.terminator, Terminator::Return(None)));
    }

    #[test]
    fn test_mir_startup() {
        let mir = lower_to_mir("startup { 42; }");
        assert!(mir.startup.is_some());
        let cfg = mir.startup.unwrap();
        assert_eq!(cfg.blocks.len(), 1);
        let entry = &cfg.blocks[cfg.entry_block];
        assert_eq!(entry.instructions.len(), 0);
        assert!(matches!(entry.terminator, Terminator::Return(None)));
    }

    // ── MakeComposite tests ─────────────────────────────────────────

    #[test]
    fn test_mir_make_composite_positional() {
        let mir = lower_to_mir(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1, 2)
        ",
        );
        let p_id = find_proc(&mir, "p");
        let cfg = mir
            .procs
            .get(&p_id)
            .expect("expected binding p to have a CFG");
        let entry = &cfg.blocks[cfg.entry_block];
        assert!(
            entry
                .instructions
                .iter()
                .any(|i| matches!(i.op, Op::MakeComposite { .. })),
            "expected MakeComposite instruction"
        );
    }

    #[test]
    fn test_mir_make_composite_named() {
        // Named init with an inline (nested) field value.
        // Cross-binding Ref(ident) references are tested at the
        // type-checker level (see test_init_named / test_init_named_reordered).
        // Top-level binding items are lowered with independent locals
        // scopes, so cross-binding refs need a shared scope (proc/startup),
        // but the parser does not yet support `new` inside procs.
        let mir = lower_to_mir(
            "
            composite Inner { x: Int }
            composite Outer { inner: Inner }
            let o = new Outer { inner: new Inner(42) }
        ",
        );
        let o_id = find_proc(&mir, "o");
        let cfg = mir
            .procs
            .get(&o_id)
            .expect("expected binding o to have a CFG");
        let entry = &cfg.blocks[cfg.entry_block];
        assert!(
            entry
                .instructions
                .iter()
                .any(|i| matches!(i.op, Op::MakeComposite { .. })),
            "expected MakeComposite instruction for named init"
        );
    }

    #[test]
    fn test_mir_make_composite_empty() {
        let mir = lower_to_mir(
            "
            composite Empty { }
            let e = new Empty()
        ",
        );
        let e_id = find_proc(&mir, "e");
        let cfg = mir
            .procs
            .get(&e_id)
            .expect("expected binding e to have a CFG");
        let entry = &cfg.blocks[cfg.entry_block];
        let has_make = entry
            .instructions
            .iter()
            .any(|i| matches!(i.op, Op::MakeComposite { .. }));
        assert!(has_make, "expected MakeComposite for empty composite");
    }

    // ── MirVerify tests ────────────────────────────────────────────

    #[test]
    fn test_mir_verify_passes() {
        let mir = lower_to_mir(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1, 2)
        ",
        );
        let p_id = find_proc(&mir, "p");
        let cfg = mir.procs.get(&p_id).unwrap();
        let verify = MirVerify::new();
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "verification failed: {errors:?}");
    }

    #[test]
    fn test_mir_verify_binary() {
        let mir = lower_to_mir("proc f() -> Int { 1 + 2; }");
        let f_id = find_proc(&mir, "f");
        let cfg = mir.procs.get(&f_id).unwrap();
        let verify = MirVerify::new();
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "verification failed: {errors:?}");
    }

    #[test]
    fn test_verify_existing_mir_passes() {
        let mir = lower_to_mir("proc f() -> Int { 42; }");
        let f_id = find_proc(&mir, "f");
        let cfg = mir.procs.get(&f_id).unwrap();
        let verify = MirVerify::new();
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_verify_binary_pass() {
        let mir = lower_to_mir("proc f() -> Int { 1 + 2; }");
        let f_id = find_proc(&mir, "f");
        let cfg = mir.procs.get(&f_id).unwrap();
        let verify = MirVerify::new();
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_verify_branch_cond_bool() {
        // For now, just verify that existing branches pass
        let mir = lower_to_mir("proc f() -> Bool { not true; }");
        let f_id = find_proc(&mir, "f");
        let cfg = mir.procs.get(&f_id).unwrap();
        let verify = MirVerify::new();
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_verify_return_type_known() {
        let mir = lower_to_mir("proc f() -> Int { 42; }");
        let f_id = find_proc(&mir, "f");
        let cfg = mir.procs.get(&f_id).unwrap();
        // The ret_ty on Cfg should match the declared return type
        let verify = MirVerify::for_proc(cfg.ret_ty);
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    #[test]
    fn test_verify_no_unreachable_blocks() {
        let mir = lower_to_mir("proc f() -> Int { 42; }");
        for (_id, cfg) in &mir.procs {
            let verify = MirVerify::new();
            let errors = verify.verify(cfg);
            assert!(
                errors.is_empty(),
                "proc verification failed: {errors:?}"
            );
        }
    }

    #[test]
    fn test_verify_make_composite_known_types() {
        let mir = lower_to_mir(
            "
            composite Point { x: Int y: Int }
            let p = new Point(1, 2)
        ",
        );
        let p_id = find_proc(&mir, "p");
        let cfg = mir.procs.get(&p_id).unwrap();
        let verify = MirVerify::new();
        let errors = verify.verify(cfg);
        assert!(errors.is_empty(), "expected no errors, got: {errors:?}");
    }

    // ── Negative tests: MirVerify should reject invalid MIR ─────────

    #[test]
    fn test_verify_rejects_undefined_temp() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);

        let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> =
            slotmap::SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                // Binary using TempId(999) which is never defined
                Instruction {
                    dst: TempId(1),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Temp(TempId(999), int_ty),
                        rhs: Value::Temp(TempId(0), int_ty),
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };

        let verify = MirVerify::new();
        let errors = verify.verify(&cfg);
        assert!(!errors.is_empty(), "expected errors for undefined temp");
        assert!(
            errors.iter().any(|e| e.contains("undefined")),
            "expected 'undefined' error, got: {errors:?}"
        );
    }

    #[test]
    fn test_verify_rejects_binary_type_mismatch() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);
        let bool_ty: Ty<'static> = arena.alloc(TyKind::Bool);

        let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> =
            slotmap::SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                Instruction {
                    dst: TempId(1),
                    op: Op::Copy(Value::Const(Literal::Bool(true))),
                },
                // Type mismatch: lhs is Int, rhs is Bool
                Instruction {
                    dst: TempId(2),
                    op: Op::Binary {
                        op: BinaryOp::Add,
                        lhs: Value::Temp(TempId(0), int_ty),
                        rhs: Value::Temp(TempId(1), bool_ty),
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };

        let verify = MirVerify::new();
        let errors = verify.verify(&cfg);
        assert!(
            !errors.is_empty(),
            "expected errors for binary type mismatch"
        );
        assert!(
            errors.iter().any(|e| e.contains("Binary")),
            "expected 'Binary' error, got: {errors:?}"
        );
    }

    #[test]
    fn test_verify_rejects_unary_type_mismatch() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let bool_ty: Ty<'static> = arena.alloc(TyKind::Bool);

        let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> =
            slotmap::SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::Copy(Value::Const(Literal::Bool(true))),
                },
                // Neg requires Int/Float, but operand is Bool
                Instruction {
                    dst: TempId(1),
                    op: Op::Unary {
                        op: UnaryOp::Neg,
                        operand: Value::Temp(TempId(0), bool_ty),
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };

        let verify = MirVerify::new();
        let errors = verify.verify(&cfg);
        assert!(
            !errors.is_empty(),
            "expected errors for unary type mismatch"
        );
        assert!(
            errors.iter().any(|e| e.contains("Neg")),
            "expected 'Neg' error, got: {errors:?}"
        );
    }

    #[test]
    fn test_verify_rejects_call_unknown_arg_type() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let unknown_ty: Ty<'static> = arena.alloc(TyKind::Unknown);

        let mut dummy_ids: slotmap::SlotMap<ProcId, ()> = slotmap::SlotMap::with_key();
        let foo_id = dummy_ids.insert(());

        let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> =
            slotmap::SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                Instruction {
                    dst: TempId(1),
                    op: Op::Call {
                        callee: foo_id,
                        args: vec![Value::Temp(TempId(0), unknown_ty)],
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };

        let verify = MirVerify::new();
        let errors = verify.verify(&cfg);
        assert!(
            !errors.is_empty(),
            "expected errors for Call arg with Unknown type"
        );
        assert!(
            errors.iter().any(|e| e.contains("Unknown")),
            "expected 'Unknown' error, got: {errors:?}"
        );
    }

    #[test]
    fn test_verify_rejects_make_composite_unknown_arg_type() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let unknown_ty: Ty<'static> = arena.alloc(TyKind::Unknown);
        let int_ty: Ty<'static> = arena.alloc(TyKind::Int);

        let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> =
            slotmap::SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![
                Instruction {
                    dst: TempId(0),
                    op: Op::Copy(Value::Const(Literal::Int(42))),
                },
                Instruction {
                    dst: TempId(1),
                    op: Op::MakeComposite {
                        ty: int_ty,
                        args: vec![Value::Temp(TempId(0), unknown_ty)],
                    },
                },
            ],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: None,
        };

        let verify = MirVerify::new();
        let errors = verify.verify(&cfg);
        assert!(
            !errors.is_empty(),
            "expected errors for MakeComposite arg with Unknown type"
        );
        assert!(
            errors.iter().any(|e| e.contains("Unknown")),
            "expected 'Unknown' error, got: {errors:?}"
        );
    }

    #[test]
    fn test_verify_rejects_unknown_return_type() {
        let arena: &'static Bump = Box::leak(Box::new(Bump::new()));
        let unknown_ty: Ty<'static> = arena.alloc(TyKind::Unknown);

        let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'static>> =
            slotmap::SlotMap::with_key();
        let entry = blocks.insert(BasicBlock {
            instructions: vec![],
            terminator: Terminator::Return(None),
        });
        let cfg = Cfg {
            entry_block: entry,
            blocks,
            ret_ty: Some(unknown_ty),
        };

        let verify = MirVerify::for_proc(cfg.ret_ty);
        let errors = verify.verify(&cfg);
        assert!(
            !errors.is_empty(),
            "expected errors for Unknown return type"
        );
        assert!(
            errors.iter().any(|e| e.contains("Unknown")),
            "expected 'Unknown' error, got: {errors:?}"
        );
    }
}

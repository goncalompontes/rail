use std::collections::HashMap;
use std::hash::Hasher;

use std::marker::PhantomData;
use std::sync::Arc;

use smolvec::SmolVec;

use chumsky::span::SimpleSpan;

use lasso::Spur;

use crate::ast::{
    self, BinaryOp, ExprKind, FieldValue, InitKind, Literal, ProgramItem, Stmt, UnaryOp,
};
use crate::parser::NodeId;
use crate::recode::error::ResolvedKind;
use crate::recode::id_vec::{Id, IdVec};
use crate::recode::module_tree::{FileModule, ModuleId, ModuleKind};
use crate::recode::store::DefStore;
use crate::recode::ty::{
    BindDef, BindId, CompDef, DeviceDef, DeviceMethod, ProcDef, ProcKind, Ty,
};

// ── Secondary storage (type-safe Id-indexed map) ──────────

/// A map indexed by `Id<K>`, storing values of type `V`.
/// Unlike `SparseVec<T>` (which has no key type), `IdMap` ensures
/// at the type level that you can only index with the correct `Id`.
pub struct IdMap<K, V> {
    slots: Vec<Option<V>>,
    _phantom: PhantomData<fn(K)>,
}

impl<K, V> IdMap<K, V> {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            _phantom: PhantomData,
        }
    }

    pub fn resize_for(&mut self, id: Id<K>) {
        let idx = id.index();
        if idx >= self.slots.len() {
            self.slots.resize_with(idx + 1, || None);
        }
    }

    pub fn get(&self, id: Id<K>) -> Option<&V> {
        self.slots.get(id.index())?.as_ref()
    }

    pub fn get_mut(&mut self, id: Id<K>) -> Option<&mut V> {
        self.slots.get_mut(id.index())?.as_mut()
    }

    pub fn insert(&mut self, id: Id<K>, value: V) {
        let idx = id.index();
        self.resize_for(id);
        self.slots[idx] = Some(value);
    }

    pub fn iter(&self) -> impl Iterator<Item = &V> {
        self.slots.iter().filter_map(|s| s.as_ref())
    }

    /// Iterate over all keys (IDs) that have been inserted.
    pub fn keys(&self) -> impl Iterator<Item = Id<K>> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| slot.as_ref().map(|_| Id::new(i)))
    }

    /// The number of slots allocated (including empty ones).
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.slots.iter_mut().filter_map(|s| s.as_mut())
    }
}

impl<K, V> Default for IdMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

// ── Proc HIR (one per procedure definition) ───────────────

/// The typed body of a single procedure.
#[derive(Debug, Clone)]
pub struct HirProc {
    /// Whether this is a Proc, Route, or Automation.
    pub kind: ProcKind,
    /// Bind IDs for each parameter, in declaration order.
    /// Populated during resolution, used by monomorphization.
    pub params: SmolVec<BindId>,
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

/// A constant-folded value in the HIR.
///
/// Every type in the type system (`Ty`) has a corresponding `Value`
/// variant so that constant folding can uniformly represent:
/// - Scalar literals (Int, Float, Bool, String, Char, Unit)
/// - Procedure references
/// - Composite values with positional fields matching `CompDef.fields`
/// - Device values with positional fields matching `DeviceDef.fields`
///
/// `Value` replaces `ast::Literal` inside HIR expressions — the scalar
/// variants match the corresponding `Literal` variants, and the compound
/// variants extend beyond what `Literal` can represent.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// An integer constant.
    Int(i64),
    /// A boolean constant.
    Bool(bool),
    /// A floating-point constant.
    Float(f64),
    /// An interned string constant.
    String(Spur),
    /// A character constant.
    Char(char),
    /// Unit — the absence of a meaningful value.
    Unit,
    /// A reference to a procedure definition (used for proc-typed values).
    Proc(Id<ProcDef>),
    /// A composite value with positional fields (matches `CompDef.fields` order).
    Composite {
        /// The composite type definition.
        def: Id<CompDef>,
        /// Field values in positional order.
        fields: Arc<[Value]>,
    },
    /// A device value with positional fields (matches `DeviceDef.fields` order).
    Device {
        /// The device type definition.
        def: Id<DeviceDef>,
        /// Field values in positional order.
        fields: Arc<[Value]>,
    },
}

impl From<Literal> for Value {
    fn from(lit: Literal) -> Self {
        match lit {
            Literal::Int(v) => Self::Int(v),
            Literal::Float(v) => Self::Float(v),
            Literal::Bool(v) => Self::Bool(v),
            Literal::String(v) => Self::String(v),
            Literal::Char(v) => Self::Char(v),
            Literal::Unit => Self::Unit,
        }
    }
}

impl std::hash::Hash for Value {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Discriminant first, so different variants never collide trivially.
        std::mem::discriminant(self).hash(state);

        match self {
            Value::Int(i) => i.hash(state),
            Value::Bool(b) => b.hash(state),
            Value::Float(f) => {
                // f64 has no Hash impl (NaN/±0.0 issues), so hash the bit pattern.
                // Note: this means NaN hashes consistently but distinct NaN bit
                // patterns will hash differently, and +0.0/-0.0 will hash
                // differently too. If your PartialEq treats those as equal,
                // normalize them here to keep Hash/Eq consistent.
                let bits = if f.is_nan() {
                    f64::NAN.to_bits() // canonicalize all NaNs
                } else if *f == 0.0 {
                    0.0f64.to_bits() // canonicalize -0.0 to +0.0
                } else {
                    f.to_bits()
                };
                bits.hash(state);
            }
            Value::String(s) => s.hash(state),
            Value::Char(c) => c.hash(state),
            Value::Unit => {}
            Value::Proc(id) => id.hash(state),
            Value::Composite { def, fields } => {
                def.hash(state);
                fields.hash(state);
            }
            Value::Device { def, fields } => {
                def.hash(state);
                fields.hash(state);
            }
        }
    }
}

/// Derive `Ty` from a `Value` — returns the type that this value inhabits.
///
/// Every `Value` maps to exactly one `Ty`:
/// | Value variant | Ty variant |
/// |---|---|
/// | `Value::Int(_)` → `Ty::Int` |
/// | `Value::Bool(_)` → `Ty::Bool` |
/// | `Value::Float(_)` → `Ty::Float` |
/// | `Value::String(_)` → `Ty::String` |
/// | `Value::Char(_)` → `Ty::Char` |
/// | `Value::Unit` → `Ty::Unit` |
/// | `Value::Proc(_)` → `Ty::Proc(_)` |
/// | `Value::Composite { def, .. }` → `Ty::Composite(def)` |
/// | `Value::Device { def, .. }` → `Ty::Device(def)` |
impl Value {
    #[must_use]
    pub fn ty(&self) -> Ty {
        match self {
            Self::Int(_) => Ty::Int,
            Self::Bool(_) => Ty::Bool,
            Self::Float(_) => Ty::Float,
            Self::String(_) => Ty::String,
            Self::Char(_) => Ty::Char,
            Self::Unit => Ty::Unit,
            Self::Proc(id) => Ty::Proc(*id),
            Self::Composite { def, .. } => Ty::Composite(*def),
            Self::Device { def, .. } => Ty::Device(*def),
        }
    }
}

#[derive(Clone, Debug)]
pub enum HirExprKind {
    /// A constant value — the result of constant folding.
    /// Replaces `Lit(Literal)` as a superset that also covers
    /// composite and device values.
    Const(Value),
    /// A name reference resolved to a binding definition.
    BindRef { name: Spur, id: Id<BindDef> },
    /// A regular procedure call: `callee(args...)`.
    Call {
        callee: Id<ProcDef>,
        args: Arc<[Id<HirExpr>]>,
    },
    /// A call to a known compiler intrinsic (device method).
    /// Each variant carries the correctly-typed fields for its EXRAIL command.
    IntrinsicCall(IntrinsicCall),
    /// A field access on a composite value: `receiver.field`.
    ///
    /// `field` is the positional index into `CompDef.fields`,
    /// verified by the type checker.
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

// ── Intrinsic calls ───────────────────────────────────────

/// A call to a device-specific EXRAIL instruction.
/// Each variant carries exactly the arguments its EXRAIL command needs.
#[derive(Clone)]
pub enum IntrinsicCall {
    TurnoutThrow {
        device: Id<HirExpr>,
    },
    TurnoutClose {
        device: Id<HirExpr>,
    },
    SignalRed {
        device: Id<HirExpr>,
    },
    SignalGreen {
        device: Id<HirExpr>,
    },
    SignalAmber {
        device: Id<HirExpr>,
    },
    SensorWait {
        device: Id<HirExpr>,
    },
    LocoForward {
        device: Id<HirExpr>,
        speed: Id<HirExpr>,
    },
    LocoReverse {
        device: Id<HirExpr>,
        speed: Id<HirExpr>,
    },
    LocoStop {
        device: Id<HirExpr>,
    },
    LocoSetSpeed {
        device: Id<HirExpr>,
        speed: Id<HirExpr>,
    },
    LocoFunctionOn {
        device: Id<HirExpr>,
        n: Id<HirExpr>,
    },
    LocoFunctionOff {
        device: Id<HirExpr>,
        n: Id<HirExpr>,
    },
}

impl std::fmt::Debug for IntrinsicCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TurnoutThrow { device } => f
                .debug_struct("TurnoutThrow")
                .field("device", &device.index())
                .finish(),
            Self::TurnoutClose { device } => f
                .debug_struct("TurnoutClose")
                .field("device", &device.index())
                .finish(),
            Self::SignalRed { device } => f
                .debug_struct("SignalRed")
                .field("device", &device.index())
                .finish(),
            Self::SignalGreen { device } => f
                .debug_struct("SignalGreen")
                .field("device", &device.index())
                .finish(),
            Self::SignalAmber { device } => f
                .debug_struct("SignalAmber")
                .field("device", &device.index())
                .finish(),
            Self::SensorWait { device } => f
                .debug_struct("SensorWait")
                .field("device", &device.index())
                .finish(),
            Self::LocoForward { device, speed } => f
                .debug_struct("LocoForward")
                .field("device", &device.index())
                .field("speed", &speed.index())
                .finish(),
            Self::LocoReverse { device, speed } => f
                .debug_struct("LocoReverse")
                .field("device", &device.index())
                .field("speed", &speed.index())
                .finish(),
            Self::LocoStop { device } => f
                .debug_struct("LocoStop")
                .field("device", &device.index())
                .finish(),
            Self::LocoSetSpeed { device, speed } => f
                .debug_struct("LocoSetSpeed")
                .field("device", &device.index())
                .field("speed", &speed.index())
                .finish(),
            Self::LocoFunctionOn { device, n } => f
                .debug_struct("LocoFunctionOn")
                .field("device", &device.index())
                .field("n", &n.index())
                .finish(),
            Self::LocoFunctionOff { device, n } => f
                .debug_struct("LocoFunctionOff")
                .field("device", &device.index())
                .field("n", &n.index())
                .finish(),
        }
    }
}

// ── Init bodies (top-level `new TypeName(args)` expressions) ─

/// The typed expression tree for a top-level init expression.
///
/// Top-level `let x = new TypeName(args)` bindings produce an `InitBody`
/// stored in `HirProgram.init_bodies`. The expression tree uses a flat
/// pool (same pattern as `ProcHir.exprs`) for uniformity with procedure
/// bodies, enabling folding and MIR lowering to handle them uniformly.
pub struct InitBody {
    /// Flat expression pool for this init expression tree.
    /// Includes all nested inline inits and field references.
    pub exprs: IdVec<HirExpr>,
    /// The root expression — a `MakeComposite` for constructors.
    pub root: Id<HirExpr>,
}

// ── Top-level compilation output ──────────────────────────

/// The fully typed output of the type-checking pass.
///
/// Contains all definitions (`DefStore`) plus the typed bodies for
/// every procedure. Procedures are referenced by their existing
/// `Id<ProcDef>` from the store — no separate ID space.
///
/// Optimization passes (const folding, inlining, DCE) transform
/// this structure in place. Codegen walks it to emit EXRAIL.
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
    pub init_bodies: IdMap<BindDef, InitBody>,
}

// ── HirBuilder ───────────────────────────────────────────

/// Builds `HirProgram` from the type checker's results.
///
/// Reads `TcSnapshot` (inferred types + resolved kinds) and walks
/// the module tree to produce typed procedure bodies. No lookups
/// are performed — all resolution information comes from the snapshot.
pub struct HirBuilder<'a, 'prog> {
    store: &'a mut DefStore,
    modules: &'a IdVec<ModuleKind<'prog>>,
    nodes: &'a HashMap<NodeId, Ty>,
    resolved: &'a HashMap<NodeId, ResolvedKind>,
    _root_id: ModuleId<'prog>,
}

impl<'a, 'prog> HirBuilder<'a, 'prog> {
    pub fn new(
        store: &'a mut DefStore,
        modules: &'a IdVec<ModuleKind<'prog>>,
        nodes: &'a HashMap<NodeId, Ty>,
        resolved: &'a HashMap<NodeId, ResolvedKind>,
        root_id: ModuleId<'prog>,
    ) -> Self {
        Self {
            store,
            modules,
            nodes,
            resolved,
            _root_id: root_id,
        }
    }

    /// Run the lowering pass. Produces `HirProgram` with typed bodies
    /// for every valid procedure.
    pub fn build(self) -> HirProgram {
        let mut proc_bodies = IdMap::new();
        let mut init_bodies = IdMap::new();
        let mut startup_proc = None;
        let file_ids: Vec<ModuleId<'prog>> = self
            .modules
            .ids()
            .filter(|&id| matches!(self.modules[id], ModuleKind::File(_)))
            .collect();

        for &module_id in &file_ids {
            let ModuleKind::File(ref module) = self.modules[module_id] else {
                continue;
            };

            for item in module.program.items {
                match item {
                    ProgramItem::Binding(def) => {
                        if let ast::BindingKind::Init(init) = &def.value
                            && let Some(&bind_id) = module.binds.get(&def.id)
                        {
                            let body = self.build_init_body(&module.binds, init);
                            init_bodies.insert(bind_id, body);
                        }
                    }
                    ProgramItem::Proc(def) => {
                        let (id, phir) = self.build_proc(module, def);
                        proc_bodies.insert(id, phir);
                    }
                    ProgramItem::Route(def) => {
                        let proc_id = *module
                            .namespace
                            .lookup_proc(*def.name)
                            .expect("route declared but not in namespace");
                        let phir = self.build_block_with_proc(module, proc_id, def.body);
                        proc_bodies.insert(proc_id, phir);
                    }
                    ProgramItem::Automation(def) => {
                        let proc_id = *module
                            .namespace
                            .lookup_proc(*def.name)
                            .expect("automation declared but not in namespace");
                        let phir = self.build_block_with_proc(module, proc_id, def.body);
                        proc_bodies.insert(proc_id, phir);
                    }
                    ProgramItem::Startup(block) => {
                        if let Some(proc_id) = module.startup_proc {
                            let phir = self.build_block_with_proc(module, proc_id, block);
                            proc_bodies.insert(proc_id, phir);
                            startup_proc = Some(proc_id);
                        }
                    }
                    ProgramItem::Composite(def) => {
                        // Lower composite method bodies to HIR.
                        // Method proc IDs are stored in CompDef.methods (not in the namespace).
                        if let Some(&Ty::Composite(comp_id)) = module.namespace.lookup_type(def.name.name) {
                            let comp = self.store.comp(comp_id);
                            for item in def.items {
                                if let ast::CompositeItem::Proc(method_def) = item {
                                    if let Some(&method_id) = comp.methods.iter()
                                        .find(|(name, _)| *name == method_def.name.name)
                                        .map(|(_, id)| id)
                                    {
                                        let mut phir = self.build_block_with_proc(module, method_id, method_def.body);
                                        phir.params = method_def.params.iter()
                                            .map(|p| module.binds[&p.name.id])
                                            .collect();
                                        proc_bodies.insert(method_id, phir);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        let store = std::mem::take(self.store);
        HirProgram {
            store,
            proc_bodies,
            startup_proc,
            init_bodies,
        }
    }

    // ── Item building ───────────────────────────────────

    /// Build a ProcHir for a procedure definition.
    fn build_proc(
        &self,
        module: &FileModule<'prog>,
        def: &ast::ProcDef<'prog>,
    ) -> (Id<ProcDef>, HirProc) {
        let proc_id = *module
            .namespace
            .lookup_proc(*def.name)
            .expect("proc declared but not in namespace");
        let mut phir = self.build_block_with_proc(module, proc_id, def.body);
        phir.params = def
            .params
            .iter()
            .map(|p| module.binds[&p.name.id])
            .collect();
        (proc_id, phir)
    }

    /// Build a ProcHir for a route, automation, or startup block.
    fn build_block_with_proc(
        &self,
        module: &FileModule<'prog>,
        proc_id: Id<ProcDef>,
        body: &ast::Block<'prog>,
    ) -> HirProc {
        let kind = self.store.proc(proc_id).kind;
        let body_hir = self.build_block(&module.binds, body);
        HirProc {
            kind,
            params: SmolVec::new(),
            body: body_hir,
        }
    }

    // ── Block / Stmt building ───────────────────────────

    /// Build a typed HirBlock from an AST block.
    ///
    /// Each block creates its own expression pool. Expression IDs are local
    /// to the block — nested blocks get their own pools.
    /// `binds` is the module's binding resolution map (NodeId → BindId).
    fn build_block(&self, binds: &HashMap<NodeId, BindId>, block: &ast::Block<'prog>) -> HirBlock {
        let mut exprs = IdVec::new();
        let stmts: Vec<HirStmt> = block
            .stmts
            .iter()
            .map(|stmt| match stmt {
                Stmt::Expr(expr) => HirStmt::Expr(self.build_expr(binds, &mut exprs, &expr)),
                Stmt::Block(b) => HirStmt::Block(self.build_block(binds, b)),
                Stmt::Binding { name, value, .. } => {
                    let value_id = self.build_expr(binds, &mut exprs, &value);
                    let ty = self.nodes.get(&value.id).copied().unwrap_or(Ty::Error);
                    HirStmt::Binding {
                        id: binds[&name.id],
                        value: value_id,
                        ty,
                    }
                }
                Stmt::Launch { call, .. } => HirStmt::Launch {
                    call: self.build_expr(binds, &mut exprs, &call),
                },
                Stmt::Fork { call, .. } => HirStmt::Fork {
                    call: self.build_expr(binds, &mut exprs, &call),
                },
                Stmt::Send { loco, call, .. } => HirStmt::Send {
                    loco: self.build_expr(binds, &mut exprs, &loco),
                    call: self.build_expr(binds, &mut exprs, &call),
                },
            })
            .collect();
        let terminator = match &block.tail {
            Some(tail) => HirTerminator::Expr(self.build_expr(binds, &mut exprs, tail)),
            None => HirTerminator::Unit,
        };
        HirBlock {
            exprs,
            stmts,
            terminator,
        }
    }

    /// Build a single HirExpr from an AST expression node.
    fn build_expr(
        &self,
        binds: &HashMap<NodeId, BindId>,
        exprs: &mut IdVec<HirExpr>,
        expr: &ast::Expr<'prog>,
    ) -> Id<HirExpr> {
        // Paren is transparent — skip to inner expression
        if let ExprKind::Paren(inner) = &expr.kind {
            return self.build_expr(binds, exprs, inner);
        }

        let id = exprs.allocate();
        let ty = self.nodes.get(&expr.id).copied().unwrap_or(Ty::Error);
        let kind = self.build_expr_kind(binds, exprs, expr.id, &expr.kind);
        exprs.assign(
            &id,
            HirExpr {
                kind,
                ty,
                span: expr.span,
            },
        );
        id
    }

    fn build_expr_kind(
        &self,
        binds: &HashMap<NodeId, BindId>,
        exprs: &mut IdVec<HirExpr>,
        expr_id: NodeId,
        kind: &ast::ExprKind<'prog>,
    ) -> HirExprKind {
        match kind {
            ExprKind::Lit(lit) => HirExprKind::Const(Value::from(lit.clone())),

            ExprKind::Path(path) => {
                let name = path.segments[0].name;
                match self.resolved.get(&expr_id) {
                    Some(ResolvedKind::ProcRef(id)) => HirExprKind::Const(Value::Proc(*id)),
                    Some(ResolvedKind::BindRef(id)) => HirExprKind::BindRef { name, id: *id },
                    _ => panic!(
                        "Path must resolve to ProcRef or BindRef, got {:#?}",
                        self.resolved.get(&expr_id)
                    ),
                }
            }

            ExprKind::Field { receiver, name: _ } => {
                let receiver_id = self.build_expr(binds, exprs, receiver);
                let (comp_id, idx) = self
                    .resolved
                    .get(&expr_id)
                    .expect("Field must have FieldAccess resolution")
                    .as_field_access();
                HirExprKind::FieldAccess {
                    receiver: receiver_id,
                    comp: comp_id,
                    field: idx,
                }
            }

            ExprKind::Call { callee, args } => {
                let _callee_id = self.build_expr(binds, exprs, callee);
                let arg_ids: Vec<Id<HirExpr>> = args
                    .iter()
                    .map(|a| self.build_expr(binds, exprs, a))
                    .collect();
                let proc_id = self
                    .resolved
                    .get(&callee.id)
                    .expect("callee must resolve to a proc")
                    .as_proc_ref();
                HirExprKind::Call {
                    callee: proc_id,
                    args: arg_ids.into(),
                }
            }

            ExprKind::MethodCall { proc, method: _, args } => {
                let receiver_id = self.build_expr(binds, exprs, proc);
                let mut all_args = vec![receiver_id];
                all_args.extend(args.iter().map(|a| self.build_expr(binds, exprs, a)));

                match self.resolved.get(&expr_id) {
                    Some(ResolvedKind::DeviceMethodCall(dm)) => {
                        let ic = match dm {
                            DeviceMethod::TurnoutThrow => IntrinsicCall::TurnoutThrow {
                                device: receiver_id,
                            },
                            DeviceMethod::TurnoutClose => IntrinsicCall::TurnoutClose {
                                device: receiver_id,
                            },
                            DeviceMethod::SignalRed => IntrinsicCall::SignalRed {
                                device: receiver_id,
                            },
                            DeviceMethod::SignalGreen => IntrinsicCall::SignalGreen {
                                device: receiver_id,
                            },
                            DeviceMethod::SignalAmber => IntrinsicCall::SignalAmber {
                                device: receiver_id,
                            },
                            DeviceMethod::SensorWait => IntrinsicCall::SensorWait {
                                device: receiver_id,
                            },
                            DeviceMethod::LocoForward => IntrinsicCall::LocoForward {
                                device: receiver_id,
                                speed: all_args[1],
                            },
                            DeviceMethod::LocoReverse => IntrinsicCall::LocoReverse {
                                device: receiver_id,
                                speed: all_args[1],
                            },
                            DeviceMethod::LocoStop => IntrinsicCall::LocoStop {
                                device: receiver_id,
                            },
                            DeviceMethod::LocoSetSpeed => IntrinsicCall::LocoSetSpeed {
                                device: receiver_id,
                                speed: all_args[1],
                            },
                            DeviceMethod::LocoFunctionOn => IntrinsicCall::LocoFunctionOn {
                                device: receiver_id,
                                n: all_args[1],
                            },
                            DeviceMethod::LocoFunctionOff => IntrinsicCall::LocoFunctionOff {
                                device: receiver_id,
                                n: all_args[1],
                            },
                        };
                        HirExprKind::IntrinsicCall(ic)
                    }
                    Some(ResolvedKind::MethodCall(method_id)) => HirExprKind::Call {
                        callee: *method_id,
                        args: all_args.into(),
                    },
                    _ => panic!("MethodCall must resolve to MethodCall or DeviceMethodCall"),
                }
            }

            ExprKind::Binary { lhs, rhs, op } => HirExprKind::Binary {
                op: *op,
                lhs: self.build_expr(binds, exprs, lhs),
                rhs: self.build_expr(binds, exprs, rhs),
            },

            ExprKind::Unary { expr: sub, op } => HirExprKind::Unary {
                op: *op,
                operand: self.build_expr(binds, exprs, sub),
            },

            ExprKind::If { cond, then, else_ } => HirExprKind::If {
                cond: self.build_expr(binds, exprs, cond),
                then: self.build_expr(binds, exprs, then),
                else_: else_.as_ref().map(|e| self.build_expr(binds, exprs, e)),
            },

            ExprKind::Block(block) => HirExprKind::Block(self.build_block(binds, block)),

            ExprKind::Paren(_) => {
                panic!("Paren should be transparent — handled in build_expr")
            }
        }
    }

    // ── Init expression building ───────────────────────────

    /// Build an `InitBody` from a top-level `InitExpr`.
    /// Produces a `MakeComposite` for constructors (composite or device),
    /// with all arguments built into the same flat pool.
    fn build_init_body(
        &self,
        binds: &HashMap<NodeId, BindId>,
        init: &ast::InitExpr<'prog>,
    ) -> InitBody {
        let mut exprs = IdVec::new();
        let root = self.build_init_expr(binds, &mut exprs, init);
        InitBody { exprs, root }
    }

    /// Recursively build an init expression (top-level or inline sub-init).
    fn build_init_expr(
        &self,
        binds: &HashMap<NodeId, BindId>,
        exprs: &mut IdVec<HirExpr>,
        init: &ast::InitExpr<'prog>,
    ) -> Id<HirExpr> {
        let ty = self
            .nodes
            .get(&init.ty.path.id)
            .copied()
            .unwrap_or(Ty::Error);

        let args: Arc<[Id<HirExpr>]> = match &init.kind {
            InitKind::Positional(args) => args
                .iter()
                .map(|a| self.build_expr(binds, exprs, a))
                .collect(),
            InitKind::Named(named_fields) => {
                let field_names: Arc<[Spur]> = match ty {
                    Ty::Composite(id) => {
                        let comp = self.store.comp(id);
                        comp.fields.iter().map(|f| f.0).collect()
                    }
                    Ty::Device(id) => {
                        let dev = self.store.device(id);
                        dev.fields.iter().map(|f| f.0).collect()
                    }
                    _ => Arc::new([]),
                };
                field_names
                    .iter()
                    .map(|name| {
                        named_fields
                            .iter()
                            .find(|fi| fi.name.name == *name)
                            .map(|fi| self.build_field_value(binds, exprs, &fi.value))
                            .or_else(|| {
                                let id = exprs.allocate();
                                exprs.assign(
                                    &id,
                                    HirExpr {
                                        kind: HirExprKind::Const(Value::Unit),
                                        ty: Ty::Error,
                                        span: init.span,
                                    },
                                );
                                Some(id)
                            })
                            .unwrap()
                    })
                    .collect()
            }
        };

        let id = exprs.allocate();
        exprs.assign(
            &id,
            HirExpr {
                kind: HirExprKind::MakeComposite { ty, args },
                ty,
                span: init.span,
            },
        );
        id
    }

    /// Build a field value expression (`Ref` or `Inline`) into the pool.
    fn build_field_value(
        &self,
        binds: &HashMap<NodeId, BindId>,
        exprs: &mut IdVec<HirExpr>,
        value: &ast::FieldValue<'prog>,
    ) -> Id<HirExpr> {
        match value {
            FieldValue::Ref(ident) => {
                let id = exprs.allocate();
                let mut ty = self.nodes.get(&ident.id).copied().unwrap_or(Ty::Error);
                let kind = match self.resolved.get(&ident.id) {
                    Some(ResolvedKind::BindRef(bind_id)) => HirExprKind::BindRef {
                        name: ident.name,
                        id: *bind_id,
                    },
                    _ => {
                        // TODO: TcSnapshot should have complete resolution data for named field refs.
                        // If we reach here there's a gap — emit error-typed const so downstream
                        // passes know the value is invalid.
                        ty = Ty::Error;
                        HirExprKind::Const(Value::Unit)
                    },
                };
                exprs.assign(
                    &id,
                    HirExpr {
                        kind,
                        ty,
                        span: ident.span,
                    },
                );
                id
            }
            FieldValue::Inline(sub_init) => self.build_init_expr(binds, exprs, sub_init),
        }
    }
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
            HirExprKind::Block(hir_block) => {
                fn foreach(
                    stmts: &[HirStmt],
                    slf: &IdVec<HirExpr>,
                    v: &mut impl FnMut(&IdVec<HirExpr>, Id<HirExpr>),
                ) {
                    for stmt in stmts {
                        match stmt {
                            HirStmt::Expr(id) => v(slf, *id),
                            HirStmt::Block(b) => foreach(&b.stmts, slf, v),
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
                foreach(&hir_block.stmts, self, &mut visit);
            }
            _ => {}
        }
    }

    /// Visit immediate child expressions of `id` and invoke `visit` on each,
    /// with mutable access to the expression pool.
    ///
    /// Following the "external visitation" pattern from
    /// <https://blog.jsbarretto.com/post/better-visitors>, this method
    /// only visits *direct* children — control over recursion is left to
    /// the caller, who can use the closure to recursively fold, transform,
    /// or stop early.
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
            _ => {}
        }
    }
}

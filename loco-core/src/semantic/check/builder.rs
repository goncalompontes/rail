//! HIR builder — constructs HirProgram from the type-checker's TcSnapshot.
use std::collections::HashMap;
use std::sync::Arc;

use chumsky::span::SimpleSpan;
use lasso::Spur;
use smolvec::SmolVec;

use crate::parser::ast::{self, ExprKind, FieldValue, InitKind, ProgramItem, Stmt};
use crate::parser::NodeId;
use crate::core::id::Id;
use crate::core::id_map::IdMap;
use crate::core::id_vec::IdVec;
use crate::error::ResolvedKind;
use crate::semantic::ir::program::{
    HirBlock, HirExpr, HirExprKind, HirProc, HirProgram, HirStmt, HirTerminator,
};
use crate::semantic::ir::ty::{BindDef, BindId, CompDef, ProcDef, Ty};
use crate::semantic::ir::value::{InitBody, IntrinsicCall, Value};
use crate::semantic::check::module_tree::{FileModule, ModuleId, ModuleKind};
use crate::semantic::ir::ty::DeviceMethod;
use crate::semantic::check::store::DefStore;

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
                            && let Some(&bind_id) = module.binds.get(&def.name.id)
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
                        if let Some(Ty::Composite(comp_id)) =
                            module.namespace.lookup_type(def.name.name)
                        {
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
                            DeviceMethod::SensorAt => IntrinsicCall::SensorAt {
                                device: receiver_id,
                            },
                            DeviceMethod::SensorAfter => IntrinsicCall::SensorAfter {
                                device: receiver_id,
                                ms: all_args[1],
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
                            DeviceMethod::SignalIsRed => IntrinsicCall::SignalIsRed {
                                device: receiver_id,
                            },
                            DeviceMethod::SignalIsGreen => IntrinsicCall::SignalIsGreen {
                                device: receiver_id,
                            },
                            DeviceMethod::SignalIsAmber => IntrinsicCall::SignalIsAmber {
                                device: receiver_id,
                            },
                            DeviceMethod::SensorIsActive => IntrinsicCall::SensorIsActive {
                                device: receiver_id,
                            },
                            DeviceMethod::TurnoutIsClosed => IntrinsicCall::TurnoutIsClosed {
                                device: receiver_id,
                            },
                            DeviceMethod::TurnoutIsThrown => IntrinsicCall::TurnoutIsThrown {
                                device: receiver_id,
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

        let args: Arc<[Id<HirExpr>]> = {
            let InitKind::Named(named_fields) = &init.kind;
                match ty {
                    Ty::Composite(id) => {
                        let comp = self.store.comp(id);
                        let field_names: Arc<[Spur]> = comp.fields.iter().map(|f| f.0).collect();
                        field_names
                            .iter()
                            .map(|name| {
                                named_fields
                                    .iter()
                                    .find(|fi| fi.name.name == *name)
                                    .map(|fi| self.build_field_value(binds, exprs, &fi.value))
                                    .or_else(|| {
                                        let id = exprs.allocate();
                                        exprs.assign(&id, HirExpr {
                                            kind: HirExprKind::Const(Value::Unit),
                                            ty: Ty::Error,
                                            span: init.span,
                                        });
                                        Some(id)
                                    })
                                    .unwrap()
                            })
                            .collect()
                    }
                    Ty::Device(id) => {
                        let dev = self.store.device(id);
                        dev.fields.iter().zip(dev.pin_requirements.iter().chain(std::iter::repeat(&None)))
                            .map(|(field, req)| {
                                if req.is_some() {
                                    let new_id = exprs.allocate();
                                    exprs.assign(&new_id, HirExpr {
                                        kind: HirExprKind::Const(Value::UnallocatedPin),
                                        ty: Ty::Pin,
                                        span: init.span,
                                    });
                                    new_id
                                } else {
                                    named_fields
                                        .iter()
                                        .find(|fi| fi.name.name == field.0)
                                        .map(|fi| self.build_field_value(binds, exprs, &fi.value))
                                        .or_else(|| {
                                            let id = exprs.allocate();
                                            exprs.assign(&id, HirExpr {
                                                kind: HirExprKind::Const(Value::Unit),
                                                ty: Ty::Error,
                                                span: init.span,
                                            });
                                            Some(id)
                                        })
                                        .unwrap()
                                }
                            })
                            .collect()
                    }
                    _ => Arc::new([]),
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
            FieldValue::Expr(expr) => self.build_expr(binds, exprs, expr),
        }
    }
}

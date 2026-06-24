<!-- stm:v1 -->
## Session Memory

### User Instructions
- …

### Long Horizon Context
- …

### Decisions
- …

### Conclusions
- …

### Active References
- …

<existing_memory>
## Session Memory

### User Instructions
- None captured yet.

### Long Horizon Context
- None captured yet.

### Decisions
- None captured yet.

### Conclusions
- None captured yet.

### Active References
- None captured yet.

</existing_memory>

<conversation_update>
USER:
Implement the MirLower struct and all lowering logic in `rail-core/src/optimizer/mir.rs` at `/home/pontes/rail`.

The file currently has MIR type definitions (TempId, Value, Op, etc.). Append the MirLower struct and implementation after the types.

## Context

The HIR has been refactored to a tree structure with types embedded directly:
- `HirExpr<'tcx>` has `kind: HirExprKind<'tcx>` and `ty: Ty<'tcx>` (embedded, not TyIdx)
- Child expressions use `Box<HirExpr<'tcx>>` (tree, not HirExprId)
- `HirProgram<'tcx>` has only `items: Vec<HirItem<'tcx>>` (no hir_exprs or type_table)
- `HirBlock<'tcx>` has `stmts: Vec<HirStmt<'tcx>>`

## MirLower struct

```rust
/// Lowers a HIR program into MIR.
pub struct MirLower<'tcx> {
    /// Counter for allocating fresh TempIds.
    next_temp: u32,
    /// Map from binding/param names to their TempId.
    locals: HashMap<Spur, TempId>,
    /// Phantom to hold the lifetime.
    _phantom: std::marker::PhantomData<&'tcx ()>,
}
```

## Lower entry point

```rust
impl<'tcx> MirLower<'tcx> {
    pub fn new() -> Self {
        MirLower {
            next_temp: 0,
            locals: HashMap::new(),
            _phantom: std::marker::PhantomData,
        }
    }

    /// Lower the entire HIR program to MIR.
    pub fn lower(&mut self, hir: &HirProgram<'tcx>) -> MirProgram<'tcx> {
        let mut procs = HashMap::new();
        let mut startup = None;

        for item in &hir.items {
            match self.lower_item(item) {
                ItemResult::Proc(name, cfg) => {
                    procs.insert(name, cfg);
                }
                ItemResult::Startup(cfg) => {
                    startup = Some(cfg);
                }
            }
        }

        MirProgram { procs, startup }
    }
}
```

## Helper for item result

```rust
enum ItemResult<'tcx> {
    Proc(Spur, Cfg<'tcx>),
    Startup(Cfg<'tcx>),
}
```

## Item lowering

```rust
fn lower_item(&mut self, item: &HirItem<'tcx>) -> ItemResult<'tcx> {
    match item {
        HirItem::ProcDef { name, params, ret_ty: _, body } => {
            let mut cfg = Cfg {
                entry_block: cfg.blocks.insert(...),
                blocks: slotmap::SlotMap::with_key(),
            };
            
            // Wait — need to create the entry block first
            ...
        }
        HirItem::Startup(body) => { ... }
    }
}
```

Actually, let me be more precise. The Cfg must be constructed properly:

```rust
fn lower_item(&mut self, item: &HirItem<'tcx>) -> ItemResult<'tcx> {
    match item {
        HirItem::ProcDef { name, params, ret_ty: _, body } => {
            let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>> = slotmap::SlotMap::with_key();
            let entry_block = blocks.insert(BasicBlock {
                instructions: vec![],
                terminator: Terminator::Unreachable,
            });
            let mut cfg = Cfg { entry_block, blocks };

            // Register params in locals map
            self.locals.clear();
            for (param_name, param_ty) in params {
                let dst = self.alloc_temp();
                cfg.blocks[entry_block].instructions.push(Instruction {
                    dst,
                    op: Op::Copy(Value::Temp(dst, *param_ty)),
                });
                self.locals.insert(*param_name, dst);
            }

            // Lower body
            self.lower_block(body, &mut cfg, entry_block);

            // Set return terminator
            cfg.blocks[entry_block].terminator = Terminator::Return;

            ItemResult::Proc(*name, cfg)
        }
        HirItem::Startup(body) => {
            let mut blocks: slotmap::SlotMap<BlockId, BasicBlock<'tcx>> = slotmap::SlotMap::with_key();
            let entry_block = blocks.insert(BasicBlock {
                instructions: vec![],
                terminator: Terminator::Unreachable,
            });
            let mut cfg = Cfg { entry_block, blocks };

            self.locals.clear();
            self.lower_block(body, &mut cfg, entry_block);
            cfg.blocks[entry_block].terminator = Terminator::Return;

            ItemResult::Startup(cfg)
        }
    }
}
```

## Block lowering

```rust
fn lower_block(&mut self, block: &HirBlock<'tcx>, cfg: &mut Cfg<'tcx>, current_block: BlockId) -> Option<Value<'tcx>> {
    let mut last_val = None;
    for stmt in &block.stmts {
        match stmt {
            HirStmt::Expr(expr) => {
                last_val = Some(self.lower_expr(expr, cfg, current_block));
            }
            HirStmt::Block(nested) => {
                last_val = self.lower_block(nested, cfg, current_block);
            }
            HirStmt::Binding { name, value } => {
                let val = self.lower_expr(value, cfg, current_block);
                let dst = self.alloc_temp();
                cfg.blocks[current_block].instructions.push(Instruction {
                    dst,
                    op: Op::Copy(val),
                });
                self.locals.insert(*name, dst);
                last_val = Some(Value::Temp(dst, value.ty));
            }
        }
    }
    last_val
}
```

## Expression lowering

```rust
fn lower_expr(&mut self, expr: &HirExpr<'tcx>, cfg: &mut Cfg<'tcx>, current_block: BlockId) -> Value<'tcx> {
    match &expr.kind {
        HirExprKind::Lit(lit) => Value::Const(lit.clone()),

        HirExprKind::Path(name) => {
            let src = self.locals.get(name).copied()
                .unwrap_or_else(|| panic!("unresolved name `{}` in MIR lowering", crate::interner::resolve(*name)));
            let dst = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst,
                op: Op::Copy(Value::Temp(src, expr.ty)),
            });
            Value::Temp(dst, expr.ty)
        }

        HirExprKind::Binary { op, lhs, rhs } => {
            let lhs_val = self.lower_expr(lhs, cfg, current_block);
            let rhs_val = self.lower_expr(rhs, cfg, current_block);
            let dst = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst,
                op: Op::Binary { op: *op, lhs: lhs_val, rhs: rhs_val },
            });
            Value::Temp(dst, expr.ty)
        }

        HirExprKind::Unary { op, operand } => {
            let operand_val = self.lower_expr(operand, cfg, current_block);
            let dst = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst,
                op: Op::Unary { op: *op, operand: operand_val },
            });
            Value::Temp(dst, expr.ty)
        }

        HirExprKind::If { cond, then, else_ } => {
            // Diamond CFG: pre-allocate result temp, cond block branches to then/else,
            // both branches write to result temp and jump to join block
            self.lower_if(cond, then, else_.as_deref(), expr.ty, cfg, current_block)
        }

        HirExprKind::Block(block) => {
            match self.lower_block(block, cfg, current_block) {
                Some(val) => val,
                None => Value::Const(Literal::Bool(false)), // unit
            }
        }

        HirExprKind::Call { callee, args } => {
            let callee_name = match &callee.kind {
                HirExprKind::Path(name) => *name,
                _ => panic!("indirect calls not yet supported in MIR lowering"),
            };
            let arg_vals: Vec<Value<'tcx>> = args.iter()
                .map(|a| self.lower_expr(a, cfg, current_block))
                .collect();
            let dst = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst,
                op: Op::Call { callee: callee_name, args: arg_vals },
            });
            Value::Temp(dst, expr.ty)
        }

        HirExprKind::MethodCall { callee, method, args } => {
            let receiver_val = self.lower_expr(callee, cfg, current_block);
            let arg_vals: Vec<Value<'tcx>> = args.iter()
                .map(|a| self.lower_expr(a, cfg, current_block))
                .collect();
            let dst = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst,
                op: Op::MethodCall { receiver: receiver_val, method: *method, args: arg_vals },
            });
            Value::Temp(dst, expr.ty)
        }

        HirExprKind::Field { receiver, name } => {
            let receiver_val = self.lower_expr(receiver, cfg, current_block);
            let dst = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst,
                op: Op::Field { receiver: receiver_val, name: *name },
            });
            Value::Temp(dst, expr.ty)
        }

        HirExprKind::Paren(inner) => self.lower_expr(inner, cfg, current_block),
    }
}
```

## If-expression lowering (diamond CFG)

```rust
fn lower_if(
    &mut self,
    cond: &HirExpr<'tcx>,
    then_expr: &HirExpr<'tcx>,
    else_expr: Option<&HirExpr<'tcx>>,
    result_ty: Ty<'tcx>,
    cfg: &mut Cfg<'tcx>,
    current_block: BlockId,
) -> Value<'tcx> {
    // Lower condition
    let cond_val = self.lower_expr(cond, cfg, current_block);

    // Extract cond as TempId
    let cond_temp = match cond_val {
        Value::Temp(t, _) => t,
        Value::Const(c) => {
            let t = self.alloc_temp();
            cfg.blocks[current_block].instructions.push(Instruction {
                dst: t,
                op: Op::Copy(Value::Const(c)),

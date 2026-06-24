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
Explore the rail compiler codebase at /home/pontes/rail to prepare for a discussion about "Lowering to MIR (CFG + SSA) using basic blocks, instructions, terminators, phis."

Thoroughness: very thorough

I need to understand the following about the codebase to inform requirements gathering for a MIR pass:

1. **HIR structure**: Read `rail-core/src/semantic/hir.rs` — I need to know the exact HIR types (HirProgram, HirItem, HirExprKind, HirBlock, HirStmt, etc.) so we understand what the MIR lowering will consume.

2. **HIR production**: Read how the type checker produces HIR in `rail-core/src/semantic/type_check.rs` — specifically `check_program()`, `check_proc()`, `infer_expr()`, `infer_block()`. What does the HIR look like for a typical proc? This tells us what lowering must handle.

3. **Session/CompileOutput**: Read `rail-core/src/semantic/session.rs` — how `CompileOutput` is structured, how HIR is returned, what the pipeline stages are.

4. **AST types**: Read `rail-core/src/ast.rs` — specifically `ExprKind`, `Lit`, `BinaryOp`, `UnaryOp` variants. The MIR will need to handle all these.

5. **Existing dependencies**: Read `rail-core/Cargo.toml` — what crates are available, what might be useful for MIR (slotmap, indexmap, etc.)

6. **Test patterns**: Check how tests are structured in `rail-core/src/semantic/type_check.rs` — specifically the `#[cfg(test)]` module at the bottom.

7. **The `pretty.rs` file**: Check if there's a Display/Debug pattern for compiler IRs that MIR should follow.

8. **Check the lib.rs**: See what public modules are declared.

For each file, return:
- File path and line count
- Key types/structs/enums defined
- Key function signatures
- Any patterns that MIR lowering should follow (arena allocation, Copy handles, etc.)
- Any existing comments about MIR or codegen stages

This information will be used to inform a structured Q&A discussion about Phase 4: MIR lowering.

---

ASSISTANT:
I'll start by loading the rust-codebase skill and then explore each file systematically.

---

ASSISTANT:
Let me first check cartog status and start reading the key files.

---

ASSISTANT:
Now let me read the key source files in parallel.

---

ASSISTANT:
Now let me read the type checker and the semantic module structure.

---

ASSISTANT:
Let me continue reading the rest of the tests and search for any existing MIR or codegen references.

---

ASSISTANT:
Let me check the resolution types and parser NodeId, plus see if there's any existing documentation about pipeline phases.

---

ASSISTANT:
Let me do a couple more quick checks — the interner and unit modules.

---

ASSISTANT:
Now I have a complete picture. Here's the comprehensive summary.

---

## Codebase Exploration for MIR Lowering Discussion

### 1. HIR Structure (`rail-core/src/semantic/hir.rs` — 126 lines)

**Key types:**

```rust
pub struct HirProgram<'tcx> {
    pub items: Vec<HirItem>,
    pub hir_exprs: Vec<HirExpr>,          // flat arena of all expressions
    pub type_table: Vec<Ty<'tcx>>,         // TyIdx → type reference
}

pub enum HirItem {
    ProcDef {
        name: Spur,
        params: Vec<(Spur, TyIdx)>,        // (name, type_index)
        ret_ty: Option<TyIdx>,
        body: HirBlock,
    },
    Startup(HirBlock),
}

pub struct HirBlock {
    pub stmts: Vec<HirStmt>,
}

pub enum HirStmt {
    Expr(HirExprId),
    Block(HirBlock),
    Binding { name: Spur, value: HirExprId },
}

pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TyIdx,                         // points into type_table
}

pub enum HirExprKind {
    Lit(Literal),
    Path(Spur),                            // Interned name
    Binary { op: BinaryOp, lhs: HirExprId, rhs: HirExprId },
    Unary { op: UnaryOp, operand: HirExprId },
    If { cond: HirExprId, then: HirExprId, else_: Option<HirExprId> },
    Block(HirBlock),
    Call { callee: HirExprId, args: Vec<HirExprId> },
    MethodCall { callee: HirExprId, method: Spur, args: Vec<HirExprId> },
    Field { receiver: HirExprId, name: Spur },
    Paren(HirExprId),
}
```

**Key observations for MIR:**
- No `return` statement in HIR — proc return type is checked against the block body type
- No loops, no `while`, no `for` — only `if` expressions for control flow
- Expressions and blocks nest via `HirExprId` indices (not arena pointers)
- `HirBlock` is owned (`Vec<HirStmt>`), not arena-allocated — it can be moved into MIR
- `HirExprKind::Block(HirBlock)` contains an owned nested block (fully moved, not referenced)
- `TyIdx` maps into `type_table` in `HirProgram` — the MIR pass will need to carry this table forward

### 2. HIR Production (`rail-core/src/semantic/type_check.rs` — 1603 lines)

**Key function signatures:**

```rust
pub struct TypeChecker<'bump, 'tcx> {
    resolutions: &'bump HashMap<NodeId, ResolvedDef>,
    modules: &'bump HashMap<PathBuf, ModuleData<'bump>>,
    errors: Vec<TypeError<'tcx>>,
    interner: TypeInterner<'tcx>,
    // Pre-interned types:
    int_ty, float_ty, bool_ty, string_ty, unit_ty, unknown_ty: Ty<'tcx>,
    // HIR-building state:
    hir_exprs: Vec<HirExpr>,
    hir_items: Vec<HirItem>,
    type_table: Vec<Ty<'tcx>>,
}

// Entry point
pub fn check_program(mut self, program: &'bump Program<'bump>)
    -> (Vec<TypeError<'tcx>>, HirProgram<'tcx>);

fn check_proc(&mut self, proc: &'bump ProcDef<'bump>, decl_types: &mut HashMap<NodeId, Ty<'tcx>>);
fn infer_block(&mut self, block: &'bump Block<'bump>, decl_types: ...) -> (Ty<'tcx>, HirBlock);
fn check_stmt(&mut self, stmt: &'bump Stmt<'bump>, decl_types: ...) -> (Ty<'tcx>, HirStmt);
fn infer_expr(&mut self, expr: &'bump Expr<'bump>, decl_types: ...) -> (Ty<'tcx>, HirExprId);
fn infer_path(&mut self, path: &PathIdent<'bump>, decl_types: ...) -> Ty<'tcx>;
```

**How HIR is built for a typical proc:**
1. `check_program()` does two phases: (a) collect declared types, (b) walk items
2. `check_proc()` calls `infer_block()` on the body, then checks return type
3. `infer_block()` iterates stmts, calls `check_stmt()` for each, returns last expr's type
4. `infer_expr()` recursively infers: pushes each `HirExpr` into `self.hir_exprs`, returns its `HirExprId`
5. The `HirExprId` is a simple `usize` index into the flat expression arena
6. Types are recorded via `record_type()` → `self.type_table.push(ty)` → returns `TyIdx`

**Type system:**
```rust
pub type Ty<'tcx> = &'tcx TyKind<'tcx>;

pub enum TyKind<'tcx> {
    Int, Float, Bool, String, Unit, Unknown,
    FnDef { params: &'tcx [Ty<'tcx>], ret: Ty<'tcx> },
    Composite(Spur),
}
```

**Key MIR observation:** `TypeChecker` consumes `self` in `check_program()`, producing an owned `HirProgram`. The MIR lowerer can take `HirProgram` by value and consume it.

### 3. Session/CompileOutput (`rail-core/src/semantic/session.rs` — 126 lines)

```rust
pub struct CompileOutput<'bump, 'tcx> {
    pub program: &'bump Program<'bump>,
    pub modules: HashMap<PathBuf, ModuleData<'bump>>,
    pub resolutions: HashMap<NodeId, ResolvedDef>,
    pub hir: HirProgram<'tcx>,
}

pub enum CompileError<'bump> {
    Resolution(ResolutionError),
    TypeCheck(TypeError<'bump>),
}

pub struct Session;
impl Session {
    pub fn compile<'bump>(&mut self, source_dir: &Path, arena: &'bump Bump)
        -> Result<CompileOutput<'bump, 'bump>, CompileError<'bump>>;
}
```

**Pipeline comment (line 4):** `parse → resolve → type-check → monomorphize → codegen`

**Key MIR observation:** The pipeline comment mentions "monomorphize → codegen" but neither is wired yet. `Session::compile()` currently ends at type checking. A MIR pass would slot between type-check and the (future) monomorphize/codegen passes. The `hir` field on `CompileOutput` is what the MIR pass would consume.

### 4. AST Types (`rail-core/src/ast.rs` — 658 lines)

```rust
pub enum Literal { Int(i64), Float(f64), Bool(bool), String(Spur) }

pub enum BinaryOp { Or, And, Eq, Ne, Lt, Gt, Le, Ge, Add, Sub }
pub enum UnaryOp { Not, Neg }

pub enum ExprKind<'bump, S> {
    Lit(Literal),
    Path(PathIdent<'bump, S>),
    Block(&'bump Block<'bump, S>),
    Field { receiver: Expr<'bump, S>, name: Spur },
    Call { callee: Expr<'bump, S>, args: &'bump [Expr<'bump, S>] },
    MethodCall { callee: Expr<'bump, S>, method: Spur, args: &'bump [Expr<'bump, S>] },
    Binary { lhs: Expr<'bump, S>, rhs: Expr<'bump, S>, op: BinaryOp },
    Unary { op: UnaryOp, expr: Expr<'bump, S> },
    If { cond: Expr<'bump, S>, then: Expr<'bump, S>, else_: Option<Expr<'bump, S>> },
    Paren(Expr<'bump, S>),
}

pub enum Stmt<'bump, S> {
    Expr(Expr<'bump, S>),
    Block(&'bump Block<'bump, S>),
    Binding { name: Ident<S>, value: Expr<'bump, S>, span: S },
}

pub struct Block<'bump, S> { pub stmts: &'bump [Stmt<'bump, S>] }
```

**Key MIR observation:** The AST has no `return`, `while`, `for`, `break`, or `continue` — only `if` for conditionals. Rail is expression-oriented. The MIR will need to handle if/else as branching constructs via terminators (br/br_cond).

### 5. Dependencies (`rail-core/Cargo.toml` — 16 lines)

```toml
lasso = "0.7.3"       # string interning (Spur)
logos = "0.16.1"      # lexer
chumsky = "0.13.0"    # parser combinators
ariadne = "0.6.0"     # error reporting
bumpalo = "3.20.3"    # bump allocator
either = "1.16.0"     # Either type
indexmap = "2.14.0"   # ordered hash maps
slotmap = "1.1.1"     # slot maps with generational indices
itertools = "0.15.0"  # iterator utilities
```

**Key MIR observation:** `slotmap` is excellent for MIR basic blocks (generational stable indices). `indexmap` can be used for ordered MIR entities. These are already dependencies — no new crate needed for slotmap-based `BasicBlock` indices. `lasso` for interned names is already established.

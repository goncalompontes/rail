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
You are running a structured requirements discussion for Phase 5 of the rail compiler.

## Topic
Composite instantiation lowering — adding composite type support to HIR and MIR.

## Project Context

- **Language**: Rust (edition 2024, nightly)
- **Existing architecture**: AST → Resolver → Type Checker → HIR → MIR Lower → MIR
- **HIR currently**: Only two HirItem variants — `ProcDef` and `Startup`. No composites.
- **MIR currently**: TempId, Value, Op, Instruction, BasicBlock, Cfg, MirProgram. Lowering handles ProcDef and Startup only.

## Codebase Evidence (preflight exploration)

**AST** (ast.rs):
- `CompositeDef { name, fields, items }` — top-level composite definition
- `CompositeField { name, ty }` — field declarations
- `BindingKind::Init(InitExpr)` — `new Type(args)` or `new Type { fields }`
- `InitExpr { ty: Type, kind: InitKind }` — the init expression
- `InitKind::Positional(Vec<Expr>)` — `new Type(arg1, arg2)`
- `InitKind::Named(Vec<FieldInit>)` — `new Type { field1: val1 }`
- `FieldInit { name, value }` — named field init

**Resolver** (resolution.rs):
- `ResolvedDef::Composite(NodeId)` — composite type name
- `ResolvedDef::CompositeField(NodeId)` — composite field access
- Has `resolve_composite()` method which pushes field ribs
- Composites are always exported

**Type Checker** (type_check.rs):
- Handles `ProgramItem::Composite` — collects declared types (type_rib), registers field access
- Processes `BindingKind::Init(init)` — checks argument expressions
- `TyKind::Composite(Spur)` — composite type in type system
- `FieldAccessOnNonComposite` error variant
- Currently does NOT produce any HIR for composites (HIR only has ProcDef + Startup)

**HIR** (hir.rs):
- `HirItem::ProcDef { name, params, ret_ty, body }`
- `HirItem::Startup(HirBlock)`
- No composite representation at all

**MIR** (optimizer/mir.rs):
- `MirLower` processes `HirItem::ProcDef` and `HirItem::Startup`
- Lowering creates one Cfg per proc
- Composite lowering would need new Op variants or instructions

## Topics to discuss (ONE at a time)

### 1. HIR composite representation
Should HIR get a `HirItem::Composite` variant? If so, what fields?
- Current pattern: `HirItem::ProcDef { name, params, ret_ty, body }` — fully resolved
- Composite needs: name, fields, contained proc/actor definitions
- Alternatively: composites are types only (no runtime representation) — only the `InitExpr` matters for lowering

**Recommendation**: Add `HirItem::Composite` with fields and processed methods, but the primary lowering target is `InitExpr` (the runtime construction of composites via `new`). The composite definition itself is a type-level construct that doesn't produce MIR directly — it only defines what fields exist.

### 2. MIR operations for composite construction
What MIR `Op` variants are needed?
- `Op::MakeComposite { ty: Ty, fields: Vec<(Spur, Value)> }` — construct a composite value with named field values
- `Op::MakeCompositePos { ty: Ty, args: Vec<Value> }` — positional version
- `Op::Field { receiver, name }` — already exists! Field access is already in MIR.

### 3. InitExpr lowering
How does `let c = new Point(1, 2)` lower to MIR?
- Evaluate each arg expression
- Emit `MakeComposite` with positional args
- Store result temp in locals for `c`

### 4. Verification
What tests make Phase 5 "done"?

Ask ONE question at a time. Start with Topic 1.

---

ASSISTANT:
## Suppressed Questions

Based on the preflight exploration evidence, the following questions are already answered:

- **What AST nodes exist for composites?** → answered by: ast.rs evidence (`CompositeDef`, `CompositeField`, `InitExpr`, `InitKind`, `FieldInit`)
- **What resolver constructs exist?** → answered by: resolution.rs evidence (`ResolvedDef::Composite`, `ResolvedDef::CompositeField`, `resolve_composite()`)
- **What type checker support exists?** → answered by: type_check.rs evidence (handles `ProgramItem::Composite`, `TyKind::Composite`, `BindingKind::Init`)
- **What HIR items currently exist?** → answered by: hir.rs evidence (only `ProcDef` + `Startup`, no composites)
- **What MIR operations already exist?** → answered by: optimizer/mir.rs evidence (lowering only handles `ProcDef`/`Startup`, `Op::Field` already exists)

---

## Topic 1: HIR Composite Representation

**Question:**
Should HIR get a `HirItem::Composite` variant to represent composite definitions, or should composites be treated as purely type-level (with only `InitExpr` reaching HIR/MIR)?

**Recommendation:**
Add `HirItem::Composite` with the composite definition's metadata (name, fields, contained methods), but keep it as a structural record only — it does not directly produce MIR. The runtime lowering target is `InitExpr` in `BindingKind`.

**Rationale:**
- Composites define both a type *and* a namespace for contained procs (e.g., `Point::distance`). The HIR needs to register this for name resolution downstream and for error reporting (e.g., "unknown field").
- The field list is needed during MIR lowering of `InitExpr` to know field order when lowering positional `new Point(1, 2)` — the resolver/type checker already knows field order from the definition.
- Contained methods (procs defined inside a composite) will be lowered independently as `HirItem::ProcDef` with their own receiver parameter. The `Composite` variant just records the association.
- Performance: a struct with name + field list + method list is cheap to store and never appears in hot paths.

**Alternatives:**
- Skip HIR entirely for composites — keep them only in the type checker's type_rib. The `InitExpr` lowering would query the type checker. Con: breaks HIR's role as the full resolved view of the program; introduces cross-layer coupling during lowering.
- Flatten composites into MIR type metadata only — register them as MIR types but not in HIR. Con: same coupling issue, and MIR would need type registration it doesn't currently have.

**Default if no response:**
Proceed with `HirItem::Composite` variant — it follows the existing pattern of HIR as the complete resolved view.
</conversation_update>

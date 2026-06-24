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
Research LLVM IR's type system and verification/type checking approach. I need to understand:

1. **LLVM IR type system**: What types does LLVM IR have? (i32, float, pointer, struct, array, void, function types, etc.) How are they structured? Are types opaque or structural?

2. **LLVM IR SSA form**: How does LLVM represent values? How does it handle typed SSA? What is a `Value` / `Instruction` in LLVM terms?

3. **LLVM Verifier**: LLVM has a `verifyModule()` / `verifyFunction()` pass that checks IR well-formedness. What checks does it perform?
   - Type consistency of operands
   - SSA validity (each value defined exactly once)
   - Basic block terminator rules
   - Instruction-specific constraints

4. **LLVM's use of `Undef` and `Poison`**: How does LLVM handle uninitialized or undefined values?

5. **LLVM's constant folding**: How does LLVM represent constants? (ConstantInt, ConstantFP, ConstantExpr, etc.)

Search the LLVM documentation and return a concise summary of the key concepts we should borrow for a MIR type system and verifier.

Focus on practical takeaways for our MIR:
- What types should our MIR have that it currently doesn't?
- What verification checks should MirVerify perform that it currently doesn't?
- How should instruction-level type checking work?

---

ASSISTANT:
Now I have all the information needed. Here is the consolidated research:

---

## Research: LLVM IR Type System, SSA, Verifier, Undef/Poison, and Constants

### 1. LLVM IR Type System

**Source:** LLVM LangRef §Type System (https://llvm.org/docs/LangRef.html#type-system)

LLVM has a **structural type system** with the following type categories:

| Category | Types | Notes |
|----------|-------|-------|
| **Void** | `void` | No value, no size |
| **Integer** | `iN` (i1, i8, i32, i64, ...) | Arbitrary bit width (1 to 2^23-1) |
| **Byte** | `bN` | Raw memory data in SSA registers (newer addition) |
| **Floating-point** | `half`, `bfloat`, `float`, `double`, `fp128`, `x86_fp80`, `ppc_fp128` | IEEE 754 variants |
| **Pointer** | `ptr` (opaque since LLVM 15) | Optional address space: `ptr addrspace(N)` |
| **Vector** | `<N x type>`, `<vscale x N x type>` | Fixed or scalable length |
| **Array** | `[N x type]` | Sequential in memory, constant-length |
| **Struct** | `{ type, type, ... }` (literal) or `%T = type { ... }` (identified) | Can be packed `<{ ... }>` |
| **Function** | `rettype (param types)` | Signature type |
| **Opaque struct** | `%T = type opaque` | Forward-declared, body unknown |
| **Label** | `label` | Code labels |
| **Token** | `token` | Opaque value (statepoints, etc.) |
| **Metadata** | `metadata` | Not part of instruction stream |
| **Target extension** | `target("label", ...)` | Target-specific opaque types |

**Key design points:**
- Types are **structural/literal**: `{ i32, i32 }` is the same type everywhere (uniqued by content)
- Identified struct types (`%T = type { i32, i32 }`) are **nominally typed** — never uniqued, can be recursive
- Opaque struct types are named forward declarations with no body
- Since LLVM 15, pointers are **fully opaque** (`ptr` with no pointee type)
- `Function` types are **not** first-class (can't be SSA values directly), but pointers to functions are

### 2. LLVM IR SSA Form & Value Hierarchy

**Source:** LLVM ProgrammersManual §Value class
(https://llvm.org/docs/ProgrammersManual.html#the-value-class)

```
Value
├── User
│   ├── Instruction
│   │   ├── BinaryOperator (add, sub, ...)
│   │   ├── CmpInst (icmp, fcmp)
│   │   ├── CallInst
│   │   ├── PHINode
│   │   ├── SelectInst
│   │   ├── LoadInst / StoreInst
│   │   ├── GetElementPtrInst
│   │   ├── CastInst (trunc, zext, bitcast, ...)
│   │   └── TerminatorInst (br, ret, switch, ...)
│   └── Constant
│       ├── ConstantInt
│       ├── ConstantFP
│       ├── ConstantArray / ConstantStruct
│       ├── ConstantVector / ConstantDataVector
│       ├── ConstantExpr (add, trunc, getelementptr, ... of constants)
│       ├── GlobalValue (GlobalVariable, Function)
│       ├── UndefValue / PoisonValue
│       └── BlockAddress
├── BasicBlock
└── Argument
```

**Key concepts:**
- Every `Value` has a type (`getType()`)
- Every `User` references its operand `Value`s (def-use chain)
- Each `Instruction` belongs to exactly one `BasicBlock`
- SSA: every value is defined exactly once; definitions must **dominate** all uses
- No implicit phi — uses explicit `phi` instruction: `%x = phi i32 [%val1, %bb1], [%val2, %bb2]`
- `IRBuilder` performs constant folding automatically during construction

### 3. LLVM Verifier Checks

**Source:** LLVM Passes docs (`verify` pass), Verifier.cpp
(https://llvm.org/docs/Passes.html#verify-module-verifier)

The verifier performs these categories of checks:

**Type consistency:**
- Binary operator operands must have **matching types** (both `i32` for `add`, both `float` for `fadd`)
- Memory access indices are valid for the element type
- Arithmetic operations only on first-class types
- `switch` case constants match the switched-on value's type
- Call argument types match the callee's function signature
- `ret` value type matches the function's return type

**SSA validity:**
- Each value defined exactly once
- Definitions dominate all uses (dominance check)
- PHI nodes have correct incoming values for each predecessor block

**Basic block structure:**
- Each block must end with exactly one **terminator instruction**
- The entry block must have no predecessors
- Instructions must be properly embedded in a basic block

**Instruction-specific:**
- PHI nodes must be at the **start** of a block (before any non-PHI)
- PHI node incoming blocks must be actual predecessors
- `landingpad` must be in the first BB of a function with a personality
- `invoke` must have a valid unwind target
- `alloca` must be in the entry block (for non-address-taken variables)
- `load` and `store` sizes must match the accessed type

**Constants and globals:**
- Internal global values must have initializers
- Void-typed values must not be named
- Global variable initializers must be constants

### 4. Undef and Poison

**Source:** LLVM LangRef §Undefined Values / Poison Values
(https://llvm.org/docs/LangRef.html#undefined-values)

| Concept | Meaning | Behavior |
|---------|---------|----------|
| **`undef`** | Any bit pattern; each use may see a **different** value | Deprecated, use poison instead |
| **`poison`** | Result of an erroneous operation (e.g., `add nsw` overflow) | Propagates through most instructions |
| **`freeze`** | Converts poison/undef to a **specific** well-defined value | Stops poison propagation |

**Poison propagation rules:**
- Most instructions return poison if any operand is poison
- Exceptions: `select` (only poison if the **chosen** value is poison), `freeze`
- Using poison in `br`, `switch`, `load`/`store` pointer, or `sdiv` divisor → **immediate UB**

### 5. Constants and Constant Folding

**Source:** LLVM LangRef §Constants, ProgrammersManual §Constant class
(https://llvm.org/docs/LangRef.html#constants)

- **Simple constants:** integer literals, float literals, `true`/`false`, `null`, `none`
- **Complex constants:** struct `{ i32 4, float 17.0 }`, array `[i32 42, i32 11]`, vector `<i32 42, i32 11>`
- **Special:** `zeroinitializer`, `undef`, `poison`
- **ConstantExpr:** Adds operations on constants at compile-time (e.g., `add (i32 1, i32 2)` → `i32 3`)
- **Constant folding:** `IRBuilder` automatically folds constant expressions during instruction creation (e.g., `add i32 1, 2` becomes just the constant `i32 3`)

---

## Practical Takeaways for Rail MIR

### What types should MIR have that it currently doesn't?

Current `TyKind`:
```rust
Int | Float | Bool | String | Unit | Unknown | FnDef { params, ret } | Composite(Spur)
```

**Recommended additions (from LLVM's model):**

1. **`Never`** type — mirrors LLVM's `unreachable`. Represents a type that can never be inhabited (diverging functions, panics). Enables the optimizer to delete dead code after unreachable paths.

2. **`Pointer`/`Ref` type** — If/when MIR gains memory operations (heap allocation, mutable references), it will need a pointer type. Consider `Ref(Ty)` for typed references (like LLVM's typed pointers pre-15, but explicit).

3. **Function type consistency** — `FnDef` currently stores `params` and `ret` for signature matching, but MIR's `Op::Call` doesn't verify that callee args match the signature. This is a verifier gap.

4. **Sized integer types** (i8, i16, i32, i64) — LLVM does everything in arbitrary-precision `iN`. Rail currently has a single `Int`. If Rail ever needs bit-width-specific operations or FFI, it will need sized integer variants.

### What verification checks should MirVerify perform that it currently doesn't?

Current checks (from `MirVerify::verify`):
- Temp defined (each used temp is defined somewhere in the CFG)
- MakeComposite args not Unknown
- Binary: operands are Int
- Unary: operand is Int or Bool

**Gaps vs LLVM Verifier (most critical first):**

| # | Check | LLVM equivalent | Priority |
|---|-------|-----------------|----------|
| 1 | **Binary operand type match**: both `lhs` and `rhs` must have the same type | `Binary operator operands must have matching types` | **High** |
| 2 | **Float operands**: Binary/Unary ops should accept `Float` in addition to `Int` | Arithmetic only on first-class types | **High** |
| 3 | **Call arg count/type**: `Op::Call` args must match callee's `FnDef` params | `Function call argument types must match prototype` | **High** |
| 4 | **Return type**: `Terminator::Return` must have return type matching the function's declared return type | `ret` value type must match function return type | **High** |

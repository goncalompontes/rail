# Lowering — HIR to EXRAIL IR

**File:** `loco-core/src/codegen/lower/mod.rs`

The lowering pass translates type-checked, allocated, and optimized [[Semantic/HirBuilder|HirProgram]] into [[Codegen/EXRAIL|ExrailProgram]].

```mermaid
flowchart LR
    subgraph Input["Input"]
        hp["HirProgram (optimized)"]
    end

    subgraph Pass0["Pass 0: Device Definitions"]
        walk_init["Walk init_bodies"]
        find_dev["Find MakeComposite → Ty::Device"]
        emit_def["Emit ExrailDefinition"]

        walk_init --> find_dev --> emit_def
    end

    subgraph Pass1["Pass 1: Sequences"]
        walk_procs["Walk proc bodies"]
        map_call["Map IntrinsicCall → ExrailStmt"]
        emit_seq["Emit ExrailSequence + ON* handlers"]

        walk_procs --> map_call --> emit_seq
    end

    subgraph Output["Output"]
        ep["ExrailProgram"]
        errors["Vec&lt;LowerError&gt;"]
    end

    hp --> Pass0
    hp --> Pass1
    emit_def --> ep
    emit_seq --> ep
    map_call -.->|"unlowerable → error"| errors

    style Pass0 fill:#4a6fa5,color:#fff
    style Pass1 fill:#4a6fa5,color:#fff
```

## Two Sub-Passes

### Pass 0: Device Definitions
Walks `HirProgram.init_bodies` and produces `ExrailItem::Definition` entries for each device binding. The init body's `MakeComposite` tree gives the device type and VPIN, which maps to the corresponding EXRAIL definition macro.

### Pass 1: Procedure Bodies
Walks `HirProgram.proc_bodies`:
- Regular procedures → `ExrailSequence::Sequence`
- Route procedures → `ExrailItem::Route`
- Automation procedures → `ExrailItem::Automation`
- Startup proc → `SEQUENCE(0)`

## LowerCtx

**File:** `loco-core/src/codegen/lower/ctx.rs`

```rust
pub struct LowerCtx {
    pub next_seq_id: u16,               // Monotonically increasing sequence IDs
    pub device_binds: HashMap<Id<BindDef>, ExrailBind>,  // Resolved device bindings
}
```

## Sub-Modules

| Module | Function |
|---|---|
| `lower/device.rs` | `InitBody` → `ExrailDefinition` |
| `lower/expr.rs` | `HirExpr`/`HirStmt`/`HirBlock` → `ExrailStmt` |
| `lower/sequence.rs` | `HirProc` → `ExrailSequence` with `DONE` terminator |

## Known Issues

- Loco movement commands render fabricated dot-syntax (`LOCO(id).FWD()`) that cannot compile in real EXRAIL — every locomotive-movement program this compiler produces emits invalid C++
- Signal definitions render Rust `Debug` strings as C++ tokens and only carry one VPIN (real `SIGNAL` takes three)
- Condition methods used outside `if` position panic during lowering (`unreachable!()`)
- Multiple opcode spelling mismatches between emitted and real EXRAIL names (e.g., `IFRESERVED` vs `IFRESERVE`, `IFSTASHEDHERE` vs `IFSTASHED_HERE`, `IFBITMAPALL` vs `IFBITMAP_ALL`, etc.)
- Event handler bodies are always stubbed — every `ON*` trigger emits `// TODO: handler body` and `DONE`
- `DONE` terminators may be missing in some code paths
- String escaping is absent from renderer — potential code injection surface via device names/descriptions

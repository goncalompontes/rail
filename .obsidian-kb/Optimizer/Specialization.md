# Specialization (Monomorphization)

**File:** `loco-core/src/optimizer/passes/specialize.rs`

Specialization creates type-specialized copies of procedures that are called with all-constant arguments.

```mermaid
flowchart TB
    subgraph Input["Input"]
        prog["HirProgram with generic procs"]
        calls["Call sites with constant args"]
    end

    subgraph specialize["Specialization Pass"]
        find["Find Call expr where<br/>all args are Const"]
        key["Key by (proc_id, args_tuple)<br/>check MonoCtx cache"]
        extant["Cached? → reuse"]
        clone["Clone proc body<br/>(new HirBlock + Ids)"]
        subst["Substitute const args<br/>into cloned body"]
        replace["Replace Call → Call to specialized copy"]

        find --> key
        key --> extant
        extant -->|"no"| clone
        clone --> subst
        subst --> replace
    end

    subgraph Output["Output"]
        specced["Specialized proc<br/>(constants inlined)"]
        dead["Original may become dead<br/>(DCE removes it)"]
    end

    prog --> find
    calls --> find
    replace --> specced
    replace -.-> dead

    style specialize fill:#4a6fa5,color:#fff
```

## Motivation

EXRAIL has no runtime function call mechanism with general arguments. By specializing procs at compile time, each call site gets a concrete sequence with inline values.

## MonoCtx

```rust
struct MonoCtx {
    cache: HashMap<(Id<ProcDef>, Arc<[Value]>), Id<ProcDef>>,
}
```

Keys are `(original_proc_id, constant_arguments_tuple)`. Each unique key produces at most one specialized copy.

## Algorithm

1. Walk all `Call` expressions in `HirProgram`
2. For each call, check if all arguments are `Const(Value)`:
   - If yes: look up `(proc_id, args)` in cache
   - Cache hit: redirect call to existing specialized proc
   - Cache miss: create new proc body with inlined constant values, add to cache
3. Return `true` if any specialization occurred

## Example

```rail
proc set_signal(state: Int) -> () {
    if state == 1 { sig.red() } else { sig.green() }
}

proc main() {
    set_signal(1);   // Specializes to: sig.red()
    set_signal(0);   // Specializes to: sig.green()
}
```

The original `set_signal` may be eliminated by subsequent [[DeadCodeElimination]] if no call site uses it with varying arguments.

## Limitations

- Only constant arguments trigger specialization
- Variable arguments leave the original proc in place
- Device-typed arguments (always a `BindRef`, never a `Const`) **never** trigger specialization — this is why device-typed proc params silently resolve to default device ID 1 without inlining
- Specialization is keyed on *values*, not types — two calls with the same constant values share one specialization

## Interaction

- **Follows** [[Optimizer/ConstantFolding]] — folding may expose more constant arguments
- **Precedes** [[Optimizer/Inlining]] (stub) — specialization and inlining would together eliminate indirect calls entirely
- **Precedes** [[Optimizer/DeadCodeElimination]] — unspecialized originals may become dead

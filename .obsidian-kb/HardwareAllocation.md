# Hardware Allocation Pass

**File:** `loco-core/src/optimizer/passes/allocate.rs`

This pass runs between [[Semantic/HirBuilder]] and [[Optimizer]] — it assigns physical VPINs to device definitions.

```mermaid
flowchart LR
    subgraph Input["Input"]
        prog["HirProgram<br/>(UnallocatedPin sentinels)"]
    end

    subgraph Config["HardwareConfig"]
        boards["BoardInstance list<br/>(board type, ID range)"]
        pinmap["BoardType pin mapping<br/>PinKind → physical pin"]
    end

    subgraph alloc_pass["allocate::apply()"]
        walk["Walk init_bodies"]
        find["Find MakeComposite<br/>with Ty::Device"]
        assign["Assign VPIN offset"]
        replace["Replace UnallocatedPin<br/>→ Value::Int(vpin)"]

        walk --> find --> assign --> replace
    end

    subgraph Output["Output"]
        proton["HirProgram (concrete VPINs)"]
        result["AllocationResult<br/>(device→pin wiring)"]
    end

    prog --> walk
    boards --> assign
    pinmap --> assign
    replace --> proton
    assign -.-> result

    style alloc_pass fill:#4a6fa5,color:#fff
```

## Process

1. Walks all `init_bodies` in the [[Semantic/HirBuilder|HirProgram]]
2. Finds `MakeComposite` nodes typed `Ty::Device(dev_def)`
3. Looks up `dev_def.pin_requirements` (e.g., `DigitalOut` for turnouts)
4. Calls `find_free_pin()` on the [[HardwareConfig]] allocation result
5. Replaces `MakeComposite` field entries from `Value::UnallocatedPin` → `Const(Value::Int(vpin))`

## AllocationResult

```rust
pub struct AllocationResult {
    pub boards: Vec<AllocatedBoard>,
    pub pins: Vec<AllocatedPin>,
    pub errors: Vec<LowerError>,
    pub next_free_vpin: VPin,  // Next free virtual pin number
}
```

## Known Issues

- Allocation errors (insufficient pins, unsupported pin kind) are **not** treated as hard pipeline stops — they produce errors in `AllocationResult.errors` but execution continues. `Session::compile()` never checks `AllocationResult.errors`, so board-level failures silently produce `Ok(...)`.
- Device-pin allocation failures do eventually abort the pipeline, but only because the unassigned `UnallocatedPin` placeholder trips a secondary check in lowering, **discarding the original precise diagnostic**.
- VPIN overflow silently double-allocates subsequent boards: when `next_vpin.checked_add(...)` overflows, the error is pushed but execution continues with the same stale `vpin_offset` for every board after.
- `for_children_mut` lacks a `Block` arm — `walk_init_body` in `allocate.rs` does not compensate, so nested device `MakeComposite` nodes inside block-form `if`/block expressions are never visited for pin allocation.
- The allocator has no deallocation or overcommit detection.
- Cross-board pin ordering is deterministic but not guaranteed optimal.

# HW Allocation — Implementation Plan

## Overview

The pin allocation pass runs before all other optimization passes. It walks `HirProgram.init_bodies`, finds `MakeComposite` nodes for devices, assigns VPINs from the hardware config, and replaces the pin field values with concrete VPIN integers. This lets all downstream passes (const_fold, specialize, DCE) work with fully resolved device configurations.

## Files to change

### 1. `rail-core/src/recode/ty.rs` — DeviceDef.pin_requirements + PinKind

**Add `PinKind` enum:**

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum PinKind {
    DigitalIn,
    DigitalOut,
    PWM,
    AnalogIn,
    AnalogOut,
}
```

**Add field to DeviceDef:**

```rust
pub struct DeviceDef {
    pub kind: DeviceKind,
    pub fields: SmolVec<Field>,
    pub param_ids: SmolVec<BindId>,
    pub methods: SmolVec<(Spur, Id<ProcDef>)>,
    pub pin_requirements: SmolVec<Option<PinKind>>,  // NEW
}
```

Each entry matches the corresponding field index. `None` = regular param (e.g. DCC addr). `Some(kind)` = pin that the allocator assigns.

---

### 2. `rail-core/src/recode/hw/config.rs` — Remove PinKind, import from ty

Remove the `PinKind` enum definition. Replace with:

```rust
use crate::recode::ty::PinKind;
```

---

### 3. `rail-core/src/recode/env.rs` — DEVICE_TYPES extended

**Change table from 4-tuple to 5-tuple:**

```rust
// Before: (type_name, kind, [(field, ty)], [(method, [(param, ty)])])
// After:  (type_name, kind, [(field, ty)], [Option<PinKind>], [(method, [(param, ty)])])

const DEVICE_TYPES: &[(&str, DeviceKind, &[(&str, Ty)], &[Option<PinKind>], &[(&str, &[(&str, Ty)])])] = &[
    ("turnout", DeviceKind::Turnout,
        &[("pin", Ty::Int), ("addr", Ty::Int)],
        &[Some(PinKind::DigitalOut), None],
        &[("throw", &[]), ("close", &[])]),
    ("signal", DeviceKind::Signal,
        &[("pin", Ty::Int), ("addr", Ty::Int)],
        &[Some(PinKind::PWM), None],
        &[("red", &[]), ("green", &[]), ("amber", &[])]),
    ("sensor", DeviceKind::Sensor,
        &[("pin", Ty::Int)],
        &[Some(PinKind::DigitalIn)],
        &[("wait", &[])]),
    ("loco", DeviceKind::Loco,
        &[("addr", Ty::Int)],
        &[None],
        &[("forward", &[("speed", Ty::Int)]), ...]),
    ("roster", DeviceKind::Roster, &[], &[], &[]),
];
```

**Update register_builtins() — loop destructure changes:**

```rust
for (type_name, kind, fields, pin_reqs, methods) in DEVICE_TYPES {
    // ...
    let def = DeviceDef {
        kind: *kind,
        fields: fields.iter().map(|(n, t)| Field(interner::intern(n), *t)).collect(),
        pin_requirements: pin_reqs.iter().map(|opt| *opt).collect(),
        methods: method_defs,
    };
    // ...
}
```

**ImplicitLoco gets empty pin_requirements:**

```rust
let implicit_def = DeviceDef {
    kind: DeviceKind::ImplicitLoco,
    fields: SmolVec::new(),
    param_ids: SmolVec::new(),
    pin_requirements: SmolVec::new(),
    methods: method_defs,
};
```

**Update env.rs tests** — DEVICE_TYPES index for `entry.3` (methods) shifts to `entry.4`.

**Import PinKind:**

```rust
use crate::recode::ty::{..., PinKind};
```

---

### 4. `rail-core/src/recode/typechecker.rs` — Skip pin fields in infer_init_expr

In `infer_init_expr`:

```rust
// After extracting field_info, also extract pin_mask for devices:
let (field_info, pin_mask): (Vec<(Spur, Ty)>, Vec<bool>) = match ctx.init_fields(comp_ty) {
    Some(fields) => {
        let info = fields.iter().map(|f| (f.0, f.1)).collect();
        let mask = match comp_ty {
            Ty::Device(id) => {
                let dev = ctx.store.device(id);
                dev.pin_requirements.iter().map(|r| r.is_some()).collect()
            }
            _ => vec![false; fields.len()],
        };
        (info, mask)
    }
    None => { /* error, return Ty::Error */ },
};

let pin_count = pin_mask.iter().filter(|&&m| m).count();
let required_count = field_info.len() - pin_count;
```

In the `Named` branch:

- **Count check:** Use `required_count` instead of `field_info.len()`
- **Covered check:** Skip pin fields — only report missing non-pin fields

The `Positional` branch stays unchanged — positional args include all fields (pins and non-pins). The allocator overwrites pin positions.

---

### 5. `rail-core/src/recode/hir.rs` — HirBuilder fills pin sentinels

In `build_init_expr`, the `Named` branch:

```rust
// Get pin_mask for device types
let (field_names, pin_mask): (Arc<[Spur]>, Vec<bool>) = match ty {
    Ty::Composite(id) => {
        let comp = self.store.comp(id);
        (comp.fields.iter().map(|f| f.0).collect(), vec![])
    }
    Ty::Device(id) => {
        let dev = self.store.device(id);
        let names: Arc<[Spur]> = dev.fields.iter().map(|f| f.0).collect();
        (names, dev.pin_requirements.iter().map(|r| r.is_some()).collect())
    }
    _ => (Arc::new([]), vec![]),
};
```

In the `or_else` fallback for missing named fields, use sentinel for pins:

```rust
.or_else(|| {
    let id = exprs.allocate();
    let is_pin = i < pin_mask.len() && pin_mask[i];
    let kind = if is_pin {
        HirExprKind::Const(Value::Int(i64::MIN))  // sentinel
    } else {
        HirExprKind::Const(Value::Unit)
    };
    let ty = if is_pin { Ty::Int } else { Ty::Error };
    exprs.assign(&id, HirExpr { kind, ty, span: init.span });
    Some(id)
})
```

---

### 6. `rail-core/src/recode/passes/allocate.rs` — NEW file

```rust
use crate::recode::{
    hir::{HirProgram, HirExpr, HirExprKind, Value},
    hw::allocator::{AllocateResult, PinAllocation, SourceSegment},
    hw::config::HardwareConfig,
    id_vec::{Id, IdVec},
    store::DefStore,
    ty::DeviceDef,
};

pub fn apply(program: &mut HirProgram, config: &HardwareConfig) -> AllocateResult {
    // Phase 1: allocate board VPIN ranges
    let board_result = crate::recode::hw::allocator::allocate(config);
    let mut cursors = vec![0u8; board_result.boards.len()];
    let mut pins = Vec::new();

    // Phase 2: walk all init bodies, find MakeComposite(Device(...))
    for (_bind_id, body) in program.init_bodies.iter_mut() {
        walk_init_body(
            &mut body.exprs,
            body.root,
            &board_result.boards,
            &mut cursors,
            &mut pins,
            &[],
            &program.store,
        );
    }

    AllocateResult {
        boards: board_result.boards,
        pins,
        errors: board_result.errors,
    }
}

fn walk_init_body(
    exprs: &mut IdVec<HirExpr>,
    id: Id<HirExpr>,
    boards: &[AllocatedBoard],
    cursors: &mut Vec<u8>,
    pins: &mut Vec<PinAllocation>,
    path: &[SourceSegment],
    store: &DefStore,
) {
    // Visit children first
    exprs.for_children_mut(id, |exprs, child_id| {
        walk_init_body(exprs, child_id, boards, cursors, pins, path, store);
    });

    // Check if this is a device MakeComposite
    if let HirExprKind::MakeComposite { ty: Ty::Device(def_id), args } = &exprs[id].kind {
        let def = store.device(def_id);
        let args = args.clone();
        let mut replaced = false;

        for (i, req) in def.pin_requirements.iter().enumerate() {
            if let Some(pin_kind) = req {
                // Find a board with matching pin kind and a free pin
                if let Some((board_idx, pin)) = find_free_pin(boards, cursors, *pin_kind) {
                    let vpin = boards[board_idx].vpin_offset + pin as u16;
                    cursors[board_idx] += 1;

                    // Create sentinel expression with assigned VPIN
                    let new_id = exprs.allocate();
                    exprs.assign(&new_id, HirExpr {
                        kind: HirExprKind::Const(Value::Int(vpin as i64)),
                        ty: Ty::Int,
                        span: SimpleSpan::new((), 0..0),
                    });

                    // Replace the arg
                    let mut new_args = Vec::from(&*args);
                    new_args[i] = new_id;
                    let ty = Ty::Device(*def_id);
                    exprs[id].kind = HirExprKind::MakeComposite { ty, args: new_args.into() };
                    replaced = true;

                    pins.push(PinAllocation {
                        board_index: board_idx,
                        pin,
                        vpin,
                        device: def.kind,
                        path: path.to_vec(),
                        span: SimpleSpan::new((), 0..0),
                    });
                }
            }
        }
    }
}
```

The `find_free_pin` helper finds the first board with a compatible pin kind that has remaining free pins:

```rust
fn find_free_pin(
    boards: &[AllocatedBoard],
    cursors: &[u8],
    pin_kind: PinKind,
) -> Option<(usize, u8)> {
    boards.iter().enumerate().find_map(|(idx, board)| {
        if cursors[idx] < board.pins.count && board.pins.kind.contains(&pin_kind) {
            Some((idx, cursors[idx]))
        } else {
            None
        }
    })
}
```

---

### 7. `rail-core/src/recode/hw/allocator.rs` — Add types + wiring_report

```rust
/// A single allocated pin on a board.
#[derive(Debug, Clone)]
pub struct PinAllocation {
    pub board_index: usize,
    pub pin: u8,
    pub vpin: u16,
    pub device: DeviceKind,
    pub path: Vec<SourceSegment>,
    pub span: SimpleSpan,
}

#[derive(Debug, Clone)]
pub struct SourceSegment {
    pub name: Spur,
    pub span: SimpleSpan,
}

/// Extended allocation result with pin-level details.
#[derive(Debug, Clone)]
pub struct AllocateResult {
    pub boards: Vec<AllocatedBoard>,
    pub pins: Vec<PinAllocation>,
    pub errors: Vec<String>,
}

impl AllocateResult {
    /// Generate a wiring report string.
    pub fn wiring_report(&self) -> String {
        let mut out = String::new();
        out.push_str("WIRING REPORT\n");
        out.push_str("=============\n\n");

        for (idx, board) in self.boards.iter().enumerate() {
            writeln!(out, "Board: {} at 0x{:02X} (VPIN offset: {})",
                board.type_name, board.address, board.vpin_offset).unwrap();
            let board_pins: Vec<_> = self.pins.iter().filter(|p| p.board_index == idx).collect();
            if board_pins.is_empty() {
                writeln!(out, "  (no pins allocated)\n").unwrap();
                continue;
            }
            for pin in &board_pins {
                let path_str: Vec<String> = pin.path.iter()
                    .map(|s| crate::interner::resolve(s.name).to_string())
                    .collect();
                writeln!(out, "  Pin {} → VPIN {}  {:?} {}",
                    pin.pin, pin.vpin, pin.device, path_str.join(".")).unwrap();
            }
            writeln!(out).unwrap();
        }

        out
    }
}
```

Also re-export from `mod.rs`:

```rust
pub use allocator::{AllocateResult, PinAllocation, SourceSegment};
```

---

### 8. `rail-core/src/recode/optimizer.rs` — Integrate allocation

```rust
use crate::recode::hw::allocator::AllocateResult;
use crate::recode::hw::config::HardwareConfig;

pub struct Optimizer {
    pub program: HirProgram,
    pub allocation: Option<AllocateResult>,  // NEW
    mono: MonoCtx,
}

impl Optimizer {
    pub fn new(program: HirProgram) -> Self {
        Self { program, allocation: None, mono: MonoCtx::new() }
    }

    pub fn optimize(&mut self, config: &HardwareConfig) {
        // Phase 0: pin allocation before all other passes
        let result = passes::allocate::apply(&mut self.program, config);
        self.allocation = Some(result);

        loop {
            let mut changed = false;
            changed |= passes::const_fold::apply(&mut self.program);
            changed |= passes::specialize::apply(&mut self.program, &mut self.mono);
            changed |= passes::inline::apply(&mut self.program);
            changed |= passes::dce::apply(&mut self.program);
            if !changed { break; }
        }
    }

    pub fn into_program(self) -> HirProgram {
        self.program
    }
}
```

---

### 9. `rail-core/src/recode/passes/mod.rs` — Register

```rust
pub mod allocate;
pub mod const_fold;
pub mod dce;
pub mod inline;
pub mod specialize;
```

---

## Summary of changes

| # | File | Change | Est. lines |
|---|------|--------|-----------|
| 1 | `ty.rs` | Add `PinKind`, `DeviceDef.pin_requirements` | +15 |
| 2 | `hw/config.rs` | Remove `PinKind`, import from `ty` | -10 |
| 3 | `env.rs` | DEVICE_TYPES → 5‑tuple, update register_builtins, tests | +25 |
| 4 | `typechecker.rs` | Skip pin fields in count & coverage checks | +20 |
| 5 | `hir.rs` (builder) | Fill missing pin fields with i64::MIN sentinel | +15 |
| 6 | `passes/allocate.rs` | New: allocation pass | +120 |
| 7 | `hw/allocator.rs` | Add `PinAllocation`, `AllocateResult`, `wiring_report()` | +60 |
| 8 | `optimizer.rs` | Call `allocate()` before optimization loop | +10 |
| 9 | `passes/mod.rs` | `pub mod allocate;` | +1 |
| **Total** | | | **~275 lines** |

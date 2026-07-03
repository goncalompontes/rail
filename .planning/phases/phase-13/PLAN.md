# Plan: NodeId / TempId newtype encapsulation (Phase 13a)

**Phase:** 13 (sub-phase a)
**Created:** 2026-06-26T20:54:00Z
**Status:** planned
**Parent:** Phase 13 — Full codebase refactor

## Overview

Encapsulate the inner `u32` field of `NodeId` and `TempId` to comply with Rust API Guidelines C-NEWTYPE and C-STRUCT-PRIVATE. Both types are currently `pub struct Foo(pub u32)` — the `pub` inner field means any code can construct arbitrary values, defeating the type-safety purpose of the newtype. This change makes the inner field private and provides controlled constructors/accessors.

## API Guidelines References

| Code | Guideline | Check |
|------|-----------|-------|
| C-NEWTYPE | Newtypes provide static distinctions (`struct NodeId(u32)` vs raw `u32`) | Already partially met — fields are `pub` though |
| C-STRUCT-PRIVATE | Structs have private fields, use getters/setters | **This is the fix** — make fields private |
| C-CUSTOM-TYPE | Args use custom types not bare primitives | Already met — NodeId/TempId used in signatures |
| C-CTOR | Constructors are static inherent methods (`new()`, `from_*()`) | Add `from_u32()` |
| C-DEBUG | All public types implement `Debug` | Already met on both types |
| C-CONV | Ad-hoc conversions use `as_` prefix for cheap access | Add `as_u32()` accessor |

## Constraint (inherited from Phase 13 D-04)

> No behavior changes — this is pure encapsulation. Internal construction via `NodeIdGen::next()` and `MirLower::alloc_temp()` should continue to produce values identically. Test assertions on specific numeric values should continue to compile once rewritten to use `from_u32()`.

## Files Changed

| File | Change |
|------|--------|
| `rail-core/src/parser/mod.rs` | NodeId definition: `pub u32` → `u32`; add `from_u32()` + `as_u32()` |
| `rail-core/src/optimizer/types.rs` | TempId definition: `pub u32` → `u32`; add `from_u32()` + `as_u32()` |
| `rail-core/src/optimizer/mir.rs` | `TempId(id)` → `TempId::from_u32(id)` in `alloc_temp()`; all test `TempId(N)` → `TempId::from_u32(N)` |
| `rail-core/src/optimizer/passes/mod.rs` | Test `TempId(N)` → `TempId::from_u32(N)` |
| `rail-core/src/optimizer/passes/dce.rs` | Test `TempId(N)` → `TempId::from_u32(N)` |
| `rail-core/src/optimizer/passes/fold.rs` | Test `TempId(N)` → `TempId::from_u32(N)` |
| `rail-core/src/optimizer/passes/ip.rs` | Test `TempId(N)` → `TempId::from_u32(N)` |
| `rail-core/src/optimizer/passes/cfg.rs` | Test `TempId(N)` → `TempId::from_u32(N)` |
| `rail-core/src/pretty/mod.rs` | `crate::parser::NodeId(0)` → `NodeId::from_u32(0)` in test helper `nid()` |

---

## Wave 1 — Encapsulate NodeId

### Step 1.1 — Add NodeId methods + make field private

**File:** `rail-core/src/parser/mod.rs:59-60`

Change:
```rust
pub struct NodeId(pub u32);
```
to:
```rust
pub struct NodeId(u32);
```

Add after the struct definition:
```rust
impl NodeId {
    /// Create a `NodeId` from a raw `u32` value.
    ///
    /// In production code, prefer [`NodeIdGen::next`] to ensure uniqueness.
    /// This constructor exists for test code and controlled migration paths.
    #[must_use]
    pub const fn from_u32(v: u32) -> Self {
        Self(v)
    }

    /// Return the underlying `u32` value.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}
```

**Verify:** `cargo build -p rail-core` — should fail, because `NodeIdGen::next()` constructs `NodeId(id)` directly.

### Step 1.2 — Fix `NodeIdGen::next()` to use `from_u32`

**File:** `rail-core/src/parser/mod.rs:88`

Change:
```rust
NodeId(id)
```
to:
```rust
NodeId::from_u32(id)
```

**Verify:** `cargo build -p rail-core` — should pass.

### Step 1.3 — Fix test helper `nid()` in pretty/mod.rs

**File:** `rail-core/src/pretty/mod.rs:105-107`

Change:
```rust
fn nid() -> crate::parser::NodeId {
    crate::parser::NodeId(0)
}
```
to:
```rust
fn nid() -> crate::parser::NodeId {
    crate::parser::NodeId::from_u32(0)
}
```

**Verify:** `cargo build -p rail-core && cargo test -p rail-core` — all tests pass.

### Step 1.4 — Full verification

```bash
cargo build && cargo test && cargo clippy -- -D warnings
```

---

## Wave 2 — Encapsulate TempId

### Step 2.1 — Add TempId methods + make field private

**File:** `rail-core/src/optimizer/types.rs:17-18`

Change:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TempId(pub u32);
```
to:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TempId(u32);
```

Add after the struct definition (before `Value`):
```rust
impl TempId {
    /// Create a `TempId` from a raw `u32` value.
    ///
    /// In production code, prefer [`super::mir::MirLower::alloc_temp`] or
    /// equivalent to ensure uniqueness. This constructor exists for test
    /// code and controlled migration paths.
    #[must_use]
    pub const fn from_u32(v: u32) -> Self {
        Self(v)
    }

    /// Return the underlying `u32` value.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}
```

**Verify:** `cargo build -p rail-core` — should fail due to direct `TempId(id)` constructions.

### Step 2.2 — Fix production code in mir.rs

**File:** `rail-core/src/optimizer/mir.rs:63`

Change:
```rust
TempId(id)
```
to:
```rust
TempId::from_u32(id)
```

**Verify:** `cargo build -p rail-core` — should reduce failures but still fail in test code.

### Step 2.3 — Fix TempId constructions in test code

Apply `TempId(N)` → `TempId::from_u32(N)` replacement in these files:

| File | Count | Lines (approx) |
|------|-------|----------------|
| `rail-core/src/optimizer/mir.rs` | ~21 sites | 1164-1346 |
| `rail-core/src/optimizer/passes/mod.rs` | ~8 sites | 310, 393, 403, 630, 638, 681, 692, 738 |
| `rail-core/src/optimizer/passes/dce.rs` | ~14 sites | 138, 142, 162, 166, 195, 202, 229, 257, 264, 298, 373, 413, 424, 428 |
| `rail-core/src/optimizer/passes/fold.rs` | ~46 sites | 319-1150 (scattered in test blocks) |
| `rail-core/src/optimizer/passes/ip.rs` | ~4 sites | 226, 251, 278, 285 |
| `rail-core/src/optimizer/passes/cfg.rs` | ~7 sites | 156, 160, 191, 195, 227, 252, 268, 294, 363 |

**Approach:** Use `replaceAll` where `TempId(0)` occurs; also handle `TempId(1)`, `TempId(2)`, `TempId(99)`, `TempId(999)` separately.

Note: `Value::Temp(TempId(0), ...)` patterns (11 sites across mir.rs and fold.rs) must also be updated — they are nested constructions inside `Value::Temp()`.

Note: Comments containing `TempId(N)` references (e.g. `// TempId(0) is defined but never used`) should be left as-is since they are prose references to the concept, not code.

**Verify after each file:**
```bash
cargo build -p rail-core 2>&1 | head -30
```
This shows remaining errors. Continue until no build errors remain.

### Step 2.4 — Full verification

```bash
cargo build && cargo test && cargo clippy -- -D warnings
```

---

## Wave 3 — Final Verification & Commit

### Step 3.1 — Verify all gates

```bash
cargo build               # zero warnings
cargo test                # all 252+ tests passing
cargo clippy --all-targets -- -D warnings  # zero warnings
cargo build --release     # zero warnings
```

### Step 3.2 — Final review

- Confirm no `pub u32` remains on either `NodeId` or `TempId`
- Confirm no direct `NodeId(x)` or `TempId(x)` construction remains in non-comment code:
  ```bash
  grep -rn 'NodeId([0-9]' rail-core/src/ | grep -v '//.*NodeId'
  grep -rn 'TempId([0-9]' rail-core/src/ | grep -v '//.*TempId'
  ```
- Confirm `as_u32()` is not needed by any existing code (it was added defensively for future use)

### Step 3.3 — Commit

```
refactor: encapsulate NodeId and TempId as opaque newtypes

Makes the inner u32 field private on both types (C-STRUCT-PRIVATE),
adding `from_u32()` constructors and `as_u32()` accessors. All
direct tuple constructions in production and test code are migrated
to the new constructors.

Closes C-NEWTYPE compliance for NodeId and TempId.
```

---

## Test Plan

Only existing tests need to pass — no new functionality is added, so no new tests are needed.

| Verification | Command |
|-------------|---------|
| Build | `cargo build` |
| Tests | `cargo test` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Release | `cargo build --release` |
| No direct constructions | `grep -rnE '\b(NodeId|TempId)\([0-9]' rail-core/src/ \| grep -v '//'` |

## Rollback

This is a pure refactor with zero behavior change. If issues arise:
1. `git checkout -- rail-core/src/parser/mod.rs rail-core/src/optimizer/types.rs rail-core/src/optimizer/mir.rs rail-core/src/optimizer/passes/*.rs rail-core/src/pretty/mod.rs`
2. Revert: `git revert HEAD`

The change is entirely within `rail-core/` so no external consumers are affected.

## Risk Mitigations

| Risk | Mitigation |
|------|-----------|
| Missed TempId construction in deep test code | Verify with grep after each file; final grep confirms zero |
| Comment text containing `TempId(N)` accidentally modified | Target only exact `TempId(N)` pattern outside strings/comments; use `replaceAll` carefully per unique digit value |
| NodeId/TempId used as field access `.0` somewhere | No `.0` access found in codebase search — verified during exploration |

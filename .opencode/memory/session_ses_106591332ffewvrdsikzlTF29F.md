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
Create the optimizer module scaffolding for the rail compiler at /home/pontes/rail.

## What to create

### 1. Create `rail-core/src/optimizer/mod.rs`
```rust
//! Optimization and intermediate representation passes.
//!
//! This module hosts MIR (Mid-level Intermediate Representation) types,
//! HIR-to-MIR lowering, and future optimization passes (constant folding,
//! propagation, etc.).

pub mod mir;
pub mod passes;
```

### 2. Create `rail-core/src/optimizer/passes.rs`
```rust
//! Optimization passes for MIR.
//!
//! Currently empty — passes will be added in Phase 4c (constant folding,
//! constant propagation, etc.).

```

### 3. Update `rail-core/src/lib.rs`

Read the current lib.rs first. It currently has:
```rust
pub mod ast;
pub mod interner;
pub mod lexer;
pub mod parser;
pub mod pretty;
pub mod semantic;
pub mod unit;
```

Add `pub mod optimizer;` between `pub mod parser;` and `pub mod pretty;`:
```rust
pub mod ast;
pub mod interner;
pub mod lexer;
pub mod optimizer;
pub mod parser;
pub mod pretty;
pub mod semantic;
pub mod unit;
```

## Verify

Run:
```bash
cargo build -p rail-core 2>&1
```

The build should succeed. There will be warnings about unused imports or dead code from mir.rs being empty, which is expected — we'll fill it in Step 2.

Return the build output.
</conversation_update>

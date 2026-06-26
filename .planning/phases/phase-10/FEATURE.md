# Feature: add comprehensive doc comments across the codebase

**Phase:** 10
**Created:** 2026-06-25
**Status:** defined

## Description

Add rustdoc comments to every module, public type, function, trait, field, and
enum variant in the Rail compiler codebase. Comments should be in a formal yet
relaxed tone, follow standard rustdoc conventions, and be in lowercase except
for references to types, symbols, and modules.

## Acceptance Criteria

- Every `pub fn`, `pub struct`, `pub enum`, `pub trait`, `pub type` has a doc comment
- Every module (`//!`) has a module-level doc comment explaining its purpose
- Inline `//` comments added for non-obvious logic (unsafe blocks, complex matches,
  invariants, and algorithm steps)
- `cargo build -p rail-core` succeeds
- `cargo clippy -p rail-core -- -D warnings` passes (no new warnings)
- `cargo test -p rail-core` passes (252+ tests)

## Files to cover

All source files in `rail-core/src/`:
```
rail-core/src/lib.rs
rail-core/src/ast.rs
rail-core/src/interner.rs
rail-core/src/lexer.rs
rail-core/src/pretty.rs
rail-core/src/unit.rs
rail-core/src/parser/mod.rs
rail-core/src/parser/actor.rs
rail-core/src/parser/binding.rs
rail-core/src/parser/composite.rs
rail-core/src/parser/expr.rs
rail-core/src/parser/import.rs
rail-core/src/parser/proc.rs
rail-core/src/parser/program.rs
rail-core/src/parser/startup.rs
rail-core/src/parser/stmt.rs
rail-core/src/parser/types.rs
rail-core/src/semantic/mod.rs
rail-core/src/semantic/session.rs
rail-core/src/semantic/hir.rs
rail-core/src/semantic/ir.rs
rail-core/src/semantic/resolution.rs
rail-core/src/semantic/type_check/mod.rs
rail-core/src/semantic/type_check/types.rs
rail-core/src/semantic/type_check/check.rs
rail-core/src/semantic/type_check/init.rs
rail-core/src/optimizer/mod.rs
rail-core/src/optimizer/mir.rs
rail-core/src/optimizer/passes/mod.rs
rail-core/src/optimizer/passes/cfg.rs
rail-core/src/optimizer/passes/dce.rs
rail-core/src/optimizer/passes/fold.rs
rail-core/src/optimizer/passes/ip.rs
```

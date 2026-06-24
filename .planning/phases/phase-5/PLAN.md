# Fix all clippy warnings in rail-core

## Changes
1. ast.rs: add `#[allow(clippy::too_many_arguments)]` to ProcDef::new
2. mir.rs: add `impl Default for MirLower` and `MirVerify`
3. mir.rs: remove redundant `*` deref (line 451)
4. mir.rs: collapse nested ifs (lines 627, 634, 647, 699)
5. import.rs: return directly instead of let-binding
6. parser/mod.rs: add `impl Default for NodeIdGen`
7. pretty.rs: add `impl Default for PrettyCtx`
8. resolution.rs: add `impl Default for Resolver`
9. resolution.rs: remove unused `buffer` parameter from `load_module_recursive`
10. resolution.rs: replace `&*expr.kind` with `expr.kind`
11. session.rs: add `impl Default for Session`
12. type_check.rs: collapse nested ifs (lines 128, 1063, 1091, 1108)

## Verification
- `cargo clippy -p rail-core -- -D warnings 2>&1` — 0 warnings
- `cargo build -p rail-core 2>&1` — builds cleanly
- `cargo test -p rail-core 2>&1` — all tests pass

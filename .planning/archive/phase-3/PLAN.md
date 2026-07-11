# Fix HIR test issues in type_check.rs

## Changes
1. Fix 2 test helpers (type_check_source, type_check_to_hir) to panic on parse/resolution failure instead of returning empty
2. Fix 4 HIR test functions: add `;` to source strings, remove `#[ignore]`
3. Verify with `cargo test -p rail-core`
# Fix high-priority code review issues

## Phase 1: Fix issues
1. Add HashSet import and insert main program into modules in session.rs
2. Add Float/String builtin type registration in resolution.rs
3. Add check_expr method and UnknownTypeName usage in type_check.rs
4. Simplify error formatting in session.rs

## Phase 2: Verify
5. cargo build -p rail-core
6. cargo test -p rail-core
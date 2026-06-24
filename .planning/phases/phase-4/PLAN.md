# Fix MIR code review findings

Apply 5 HIGH-severity fixes to `rail-core/src/optimizer/mir.rs`:

1. Entry block terminator: only set Return if terminator is still Unreachable
2. Param init: remove Copy from uninitialized temp
3. Path lookup: use expect() with invariant comment
4. Call callee: use panic! with invariant comment
5. If-without-else: keep Bool(false) with better comment

Verify with `cargo build -p rail-core && cargo test -p rail-core`

//! Snapshot tests for MIR lowering.
//!
//! Run with `INSTA_UPDATE=always` to update all snapshots:
//! ```bash
//! INSTA_UPDATE=always cargo test -p rail-core -- snapshot
//! ```
//!
//! Or review interactively:
//! ```bash
//! cargo insta review
//! ```

mod helpers;

#[test]
fn test_mir_snapshot_empty_startup() {
    let mir = helpers::source_to_mir("startup { }");
    insta::assert_snapshot!("mir_empty_startup", format!("{mir}"));
}

#[test]
fn test_mir_snapshot_lit_int() {
    let mir = helpers::source_to_mir(r#"proc f() -> Int { 42; } startup { f(); }"#);
    insta::assert_snapshot!("mir_lit_int", format!("{mir}"));
}

#[test]
fn test_mir_snapshot_binary_add() {
    let mir = helpers::source_to_mir(r#"proc f() -> Int { 1 + 2; } startup { f(); }"#);
    insta::assert_snapshot!("mir_binary_add", format!("{mir}"));
}

#[test]
fn test_mir_snapshot_proc_call() {
    let mir = helpers::source_to_mir(
        r#"
        proc helper() -> Int { 42; }
        proc main() -> Int { helper(); }
        startup { main(); }
    "#,
    );
    insta::assert_snapshot!("mir_proc_call", format!("{mir}"));
}

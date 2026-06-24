# Discussion: Architecture audit and design improvements across the compiler pipeline

**Phase:** 7
**Date:** 2026-06-24
**Topic:** Code quality audit and targeted improvements

## Preflight Evidence Used

- Tech stack: Rust edition 2024, bumpalo, lasso, chumsky, ariadne, slotmap
- Prior decisions loaded: D-01 through D-19 from phases 1-6
- Issues identified from prior code reviews, build warnings, and clippy runs
- Questions suppressed by evidence: 4

## Decisions

D-20: **Phase 7 scope** — Priority order:
- P0: Fix 29 clippy errors (blocking `-D warnings`)
- P1: Workspace resolver v1→v3
- P2: MirLower panics → Result return
- P3: Missing Debug derives on HirProgram, HirItem
- P4: Add `Literal::Unit` to replace `Bool(false)` placeholder
- P5: Create `.rustfmt.toml` + `clippy.toml` configs
- P6: Start `docs/` directory with Rail language documentation

D-21: **Acceptance criteria** — Phase 7 is done when:
- All clippy errors fixed — `cargo clippy -- -D warnings` passes
- Workspace resolver warning resolved
- MirLower returns `Result` instead of panicking
- Debug derives on HirProgram, HirItem
- `Literal::Unit` variant added, replacing `Bool(false)` placeholder
- `.rustfmt.toml` and `clippy.toml` created
- `docs/` directory started with Rail language documentation
- `cargo test` passes with no regressions
- `cargo doc --no-deps` passes without errors

D-22: **Optimization rework scope** — Option C: Move passes to `passes.rs` + tests + inter-procedural folding/propagation/DCE + branch elimination + Jump chain collapsing.
- Rationale: Phase 6b implemented intra-procedural optimization only. The next step extends to inter-procedural (call-aware) passes, plus branch elimination and jump chain collapsing for cleaner CFGs before codegen.
- Note: Phase assignment TBD — does not match planned Phase 8 ("State machine registration") on roadmap. Likely new sub-phase or Phase 8 scope adjustment.

## Answered Recommendations

RQ-01: Scope selection — user agreed with P0-P6 priority order
RQ-02: Acceptance criteria — user agreed to add test regression and doc compilation checks

## Suppressed Questions

- "What is the tech stack?" — answered by: prior phases (Rust 2024, known dependencies)
- "What is the current architecture?" — answered by: prior phases (parse → HIR → MIR pipeline)
- "What are the known issues?" — answered by: code reviews, build output, clippy runs across phases 1-6
- "Is there a ROADMAP?" — answered by: .planning/ROADMAP.md (9 phases)

## Open Questions

1. Inter-procedural approach — how to handle recursive calls and constant propagation across calls (see below).
2. Phase assignment — should this optimization rework be a new phase (e.g., Phase 6c) or folded into Phase 8?

## Next Steps

Run /fd-plan to create an implementation plan from these decisions. Since this is an explore workflow, the plan will cover P0-P6 in dependency order. Most items are independent (clippy, resolver, docs, configs) and can run in parallel.

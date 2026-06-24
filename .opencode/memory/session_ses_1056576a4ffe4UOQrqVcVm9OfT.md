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
Continue the Phase 7 discussion. Record the new decision.

## Decision Captured

D-20: **Phase 7 scope** — Priority order: P0 (clippy), P1 (resolver), P2 (MirLower Result), P3 (Debug derives), P4 (Literal::Unit), P5 (fmt/clippy config), P6 (docs). Items deferred: integration tests, railc CLI, type error spans, Session multi-error, hash collision, unknown-issue audit.

## Remaining topics

### Acceptance criteria
How do we know Phase 7 is done?
- All clippy errors fixed (cargo clippy -- -D warnings passes)
- Workspace resolver warning fixed
- MirLower returns Result instead of panicking
- Debug derives on HirProgram, HirItem
- Literal::Unit replaces Bool(false) placeholder
- .rustfmt.toml + clippy.toml created
- docs/ directory started

### Risks
Any concerns about fixing clippy warnings in existing code? (Some clippy fixes change formatting or add default impls — should be safe but worth noting.)

Ask ONE question at a time. Start with acceptance criteria.

---

ASSISTANT:
Question:
The acceptance criteria you outlined cover P0-P6 tasks. Should "cargo test passes with no regressions" be an explicit AC? And should we add "cargo doc --no-deps passes without warnings" to ensure docs start clean?

Recommendation:
Yes, add both. Phase 7 restructures internal code (clippy fixes change formatting, MirLower goes from panicking to returning Result), and we need to guarantee nothing regresses. Docs won't be complete but should compile without errors.

Rationale:
- Clippy fixes can alter control flow (e.g., removing unnecessary `return`), so existing tests must still pass.
- MirLower changing from `-> Type` to `-> Result<Type>` is a significant signature change — regressions are possible.
- The FEATURE.md lists "architecture audit" as the theme, and clean docs compilation is a baseline quality gate.

Alternatives:
- Skip "no regressions" implicitly (dangerous — no safety net for refactoring).
- Skip doc compilation check (acceptable if docs PR is deferred, but risks broken doc references later).

Default if no response:
Add both ACs: "cargo test passes with no regressions" and "cargo doc --no-deps passes without warnings".
</conversation_update>

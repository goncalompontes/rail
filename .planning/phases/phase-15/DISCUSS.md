# Discussion: EXRAIL Language Research & Documentation

**Phase:** 15
**Date:** 2026-07-03
**Topic:** EXRAIL language research — syntax, semantics, CommandStation-EX codebase reverse-engineering, documentation

## Preflight Evidence Used

- Tech stack: Rust (edition 2024, nightly), Cargo workspace, logos/chumsky/ariadne/bumpalo/lasso
- Compiler pipeline: Lexer → Parser → Name Resolution (two-phase, rib stacks) — type checking and codegen not yet implemented
- Target: DCC-EX CommandStation EXRAIL language
- Prior phases: 14 completed (last: diagnostic quality improvement)
- Codebase mapping: Exists in .codebase/ with full STACK, ARCHITECTURE, STRUCTURE, CONVENTIONS docs
- Codegraph: Installed and fresh
- No prior DISCUSS.md for Phase 15
- PROJECT.md does not exist

## Decisions

### D-01: Research Scope
**Topic:** Scope boundaries for EXRAIL research
**Decision:** Syntax + Semantics documentation + CommandStation-EX codebase reverse-engineering
**Rationale:** Need enough information to understand the language scope AND its implementation to confidently generate correct EXRAIL code. Hardware layer not needed.

### D-02: Codebase Analysis Depth
**Topic:** How deep into CommandStation-EX C++ codebase
**Decision:** Parser + Runtime executor (not hardware layer)
**Rationale:** Sufficient semantic understanding for correct codegen without hardware protocol overhead.

### D-03: Output Format
**Topic:** Deliverable document structure
**Decision:** Markdown spec with formal EBNF grammar + annotated explanations
**Rationale:** Directly supports codegen implementation — EBNF becomes the target grammar spec, annotations explain edge cases and semantics.

### D-04: Acceptance Criteria
**Topic:** Definition of done
**Decision:** Document structure checklist — specific sections must be written with status (draft/final): grammar overview, each EXRAIL construct, variable system, control flow, built-in commands, error handling.
**Rationale:** Provides clear bounded deliverables.

### D-05: Constraints & Exclusions
**Topic:** What to exclude from research
**Decision:** Exclude legacy EXRAIL versions, ecosystem tools (WiThrottle, JMRI, Engine Driver), and CommandStation HAL. EXCEPTION: Research EX-Controller for integration possibilities, plugin support, and how Rail/EXRAIL could interface with it.
**Rationale:** Keep focused but leave the integration surface open.

### D-06: Risks
**Topic:** Anticipated risks
**Decision:** Both C++ codebase unfamiliarity and EXRAIL documentation scarcity are known risks.
**Rationale:** Flag early to allocate extra time and prepare multi-source reconciliation strategies.

## Answered Recommendations

| ID | Topic | User Choice | Rationale |
|----|-------|-------------|----------|
| RQ-01 | Research Scope | Option B | Enough depth for codegen confidence without hardware overhead |
| RQ-02 | Codebase Depth | Option B | Parser + runtime provides semantic understanding |
| RQ-03 | Output Format | Option B | EBNF grammar directly supports codegen spec |
| RQ-04 | Acceptance Criteria | Option A | Section checklist provides clear bounded deliverables |
| RQ-05 | Constraints | Option D + EX-Controller carve-out | Keep focused but leave integration path open |
| RQ-06 | Risks | Option D | Both C++ and documentation risks acknowledged |

## Suppressed Questions

None — all questions were asked and answered.

## Open Questions

None — all scope boundaries defined.

## Out of Scope

- DCC hardware signal protocol and timing
- Legacy EXRAIL v1/v2 migration differences
- Ecosystem tools: WiThrottle, JMRI, Engine Driver (except EX-Controller integration research)
- CommandStation HAL / hardware abstraction layer
- Compilation of Rail frontend (lexing, parsing, name resolution)

## Next Steps

Run `/fd-plan` to create the research execution plan. The plan should include parallel work streams for:

1. EXRAIL syntax research (web search, official DCC-EX wiki, EXRAIL examples)
2. CommandStation-EX codebase clone and mapping (git clone, file structure analysis)
3. Codebase deep-dive (EXRAIL parser + runtime executor tracing)
4. EX-Controller integration research (plugin support, interface possibilities)
5. Document assembly (EBNF grammar + annotated reference + codebase walkthrough)

# Discussion: MVP EXRAIL Code Generator with Verifier

**Phase:** 20
**Date:** 2026-07-03
**Topic:** MVP EXRAIL Code Generator with Verifier

## Preflight Evidence Used

- Tech stack: Rust nightly 2024 edition, Cargo workspace (rail-core, railc)
- Prior decisions loaded: yes (phases 1-19 complete)
- Questions suppressed by evidence: 9
- Codebase exploration via codegraph: fresh index available

## Suppressed Questions

- "What is the tech stack?" → Rust nightly, Cargo workspace (from STACK.md, Cargo.toml)
- "What does the compiler pipeline look like?" → Source→Lexer→Parser→Resolution→TypeCheck→MIR→Optimize→Codegen (from lib.rs)
- "Does a codegen module already exist?" → No, greenfield (from lib.rs: "Codegen — (planned) EXRAIL output")
- "How does the MIR verifier work?" → MirVerify struct, verify() → Vec, checks instruction types/TempId refs/branch types/call args (from optimizer/mir.rs)
- "What EXRAIL commands are already mapped?" → 19 IntrinsicKind variants with exrail_command() methods (from intrinsic.rs)
- "Is there a `codegen` module declared?" → No (no `mod codegen` in lib.rs)
- "Is there a `unit.rs` placeholder?" → Yes, exists but empty
- "What MIR types will codegen consume?" → MirProgram { procs, proc_names, startup } with Cfg, BasicBlock, Instruction, Op, Terminator (from optimizer/types.rs)
- "Is this a UI feature?" → No, this is a compiler backend

## Decisions

D-01: MVP Codegen Scope — Intrinsic calls + control flow (branch/jump) + constants + procedures + startup covered. Method, Field, Composite, Binary/Unary ops deferred.
D-02: Reference Snippet — Start with a simpler snippet (e.g., turnout controller) exercising a few intrinsic calls and startup block, then build up complexity.
D-03: EXRAIL Verifier Design — The verifier performs structural + semantic + type checks on an EXRAIL intermediate representation. Requires: (1) an EXRAIL IR data structure, (2) an EXRAIL language specification document, (3) a verifier pass that validates typed EXRAIL IR before text emission.
D-04: EXRAIL Specification Sources — Two sources: (1) DCC-EX website documentation, (2) DCC-EX CommandStation source code at github.com/DCC-EX/CommandStation-EX to extract real features.
D-05: Pipeline Integration — Codegen runs as final step inside Session::compile, producing ExrailProgram stored in CompileOutput.exrail. Verifier validates before text emission. railc calls emit().
D-06: Out of Scope — Only method/field/composite/binary MIR lowering variants excluded. All other work (verifier, spec doc research, codegen) is in scope.

## Open Questions

(none)

## Next Steps

Since this is a complex workflow (new subsystem, architectural change, TDD enforced), the next step is:

Run `/fd-plan` to create an implementation plan from these decisions. The plan should cover:
1. EXRAIL specification document creation (D-04 research)
2. EXRAIL IR data structure design (D-03)
3. MIR-to-EXRAIL lowering (intrinsic calls + control flow, D-01)
4. EXRAIL verifier (type-checking at EXRAIL level, D-03)
5. Pipeline integration into Session::compile and railc (D-05)
6. Test fixtures using the snippet approach (D-02)

# Plan: EXRAIL Language Research & Documentation

**Phase:** 15
**Created:** 2026-07-03
**Status:** confirmed
**Workflow:** explore

## Decision Trace

| D-ID | Topic | Plan Coverage |
|------|-------|---------------|
| D-01 | Scope | All waves — syntax + semantics + CommandStation codebase (no hardware) |
| D-02 | Codebase Depth | Wave 2 (clone + map), Wave 3 (parser + runtime deep-dive) |
| D-03 | Output Format | Wave 5 assembles EBNF grammar + annotated markdown spec |
| D-04 | Acceptance Criteria | Each wave has specific deliverables; final doc checklist in Wave 5 |
| D-05 | Constraints | Waves exclude legacy EXRAIL and ecosystem tools; Wave 4 covers EX-Controller |
| D-06 | Risks | Extra time allocated for C++ reading + multi-source reconciliation |

## Execution Strategy

- Parallel-first: independent research streams run concurrently where possible
- Dependency order: codebase clone (Wave 2) must complete before deep-dive (Wave 3)
- Document assembly (Wave 5) is the integration step — depends on all research waves
- Each wave is independently verifiable

## Waves

### Wave 1: EXRAIL Syntax Research — Web Discovery

**Trace:** D-01 (scope: syntax), D-03 (EBNF foundation), D-06 (multi-source reconciliation)
**Dependencies:** None

Research EXRAIL via web search and official documentation sources:

1. **Search DCC-EX official documentation** — wiki.dcc-ex.com, DCC-EX GitHub repositories, official EXRAIL command reference
2. **Search community resources** — model railroad forums, DCC-EX Discord/community, example scripts
3. **Collect EXRAIL scripts/examples** — find real-world `.exrail` or `.exr` files from repos, gists, forums
4. **Identify EXRAIL language constructs** — document all: variables, control flow (if/else, loops), expressions, statements, built-in commands, macro system
5. **Note contradictions and ambiguities** — where docs disagree or are unclear, flag for codebase verification

**Deliverables:**
- Raw research notes: `research/exrail-syntax-notes.md`
- Collected example scripts in `research/examples/`
- Preliminary construct inventory (sections for the final doc)

**Verify:** At least 3 distinct documentation sources consulted. Construct inventory covers all language features mentioned in the official docs.

---

### Wave 2: CommandStation-EX Clone & Mapping

**Trace:** D-01 (scope: codebase reverse-engineering), D-02 (codebase depth), D-05 (exclusions)
**Dependencies:** None (runs parallel to Wave 1)

Clone and map the CommandStation-EX C++ codebase to understand its internal architecture:

1. **Git clone** — `git clone https://github.com/DCC-EX/CommandStation-EX.git`
2. **Directory structure mapping** — identify all relevant directories:
   - EXRAIL parser files (lexer, parser, AST types)
   - EXRAIL runtime executor (interpreter/evaluator)
   - Built-in command implementations
   - HAL / hardware abstraction (mark as out-of-scope per D-02)
3. **Build system analysis** — PlatformIO? Arduino? Make? Dependencies?
4. **File inventory** — list all files directly related to EXRAIL parsing and execution
5. **Identify key data structures** — how EXRAIL represents programs internally (AST nodes, VM bytecode, or direct execution?)

**Deliverables:**
- Repository clone at `research/CommandStation-EX/`
- Codebase map: `research/cs-structure-map.md`
- File inventory with relevance annotations (in-scope vs out-of-scope per D-02)

**Verify:** Directory structure mapped. Key EXRAIL-related files identified. Build system understood.

---

### Wave 3: Codebase Deep-Dive — Parser + Runtime

**Trace:** D-01 (semantics), D-02 (parser + runtime depth), D-06 (C++ unfamiliarity risk)
**Dependencies:** Wave 2 must complete first

Deep-dive into the CommandStation-EX EXRAIL implementation:

1. **EXRAIL Lexer Analysis** — read the tokenizer/lexer:
   - What tokens exist? Keywords? Operators?
   - How are strings, numbers, identifiers lexed?
   - Error handling in the lexer?

2. **EXRAIL Parser Analysis** — read the parser:
   - What is the grammar (derive EBNF from C++ code)?
   - How are statements parsed? Expressions? Blocks?
   - Operator precedence?
   - Parse error handling?

3. **EXRAIL AST / IR Analysis** — read the internal representation:
   - What data structures hold parsed programs?
   - How are variables represented? Procedures? Conditions?
   - How are built-in commands structured?

4. **EXRAIL Runtime Executor Analysis** — read the interpreter:
   - How is the EXRAIL program executed? (AST walker? Bytecode VM? Direct execution?)
   - How does control flow work? (if/else branching, loops, conditionals)
   - How are variables scoped and resolved at runtime?
   - How are built-in DCC commands dispatched?
   - What is the execution model? (event loop? tick-based? sequential?)

5. **Edge Cases & Quirks** — identify:
   - Undocumented behaviors
   - Implementation limitations
   - Deviations from documentation
   - Corner cases in the runtime

**Deliverables:**
- Reverse-engineered EBNF grammar from parser code: `research/exrail-grammar-re.md`
- Runtime execution model document: `research/exrail-runtime.md`
- Edge cases and quirks log: `research/exrail-quirks.md`

**Verify:** Every EXRAIL construct identified in Wave 1 is traced through the parser and runtime. No construct remains undocumented.

---

### Wave 4: EX-Controller Integration Research

**Trace:** D-05 (EX-Controller carve-out)
**Dependencies:** None (runs parallel to Waves 1-2)

Research the EX-Controller tool for integration possibilities:

1. **What is EX-Controller?** — purpose, architecture, how it connects to CommandStation
2. **Plugin system** — does EX-Controller support plugins? How are they loaded? What API is available?
3. **Custom command support** — can EX-Controller be extended with custom panels, buttons, or automation?
4. **Integration surface** — how could a Rail-generated EXRAIL program be deployed and managed through EX-Controller?
5. **Web/API interface** — does EX-Controller expose an HTTP API, WebSocket, or other programmatic interface?

**Deliverables:**
- EX-Controller research document: `research/ex-controller-integration.md`

**Verify:** Plugin model understood. Integration possibilities documented with concrete findings (not speculation).

---

### Wave 5: Document Assembly — Final Deliverable

**Trace:** D-03 (EBNF + annotated markdown), D-04 (section checklist)
**Dependencies:** Waves 1, 3, 4 must complete (needs all research findings)

Assemble the final EXRAIL reference document with formal EBNF grammar:

1. **Create document structure** with these sections (per D-04 checklist):
   - [ ] **1. Introduction & Scope** — purpose of this document, relationship to Rail compiler
   - [ ] **2. EXRAIL Grammar (EBNF)** — complete formal grammar, the source of truth
   - [ ] **3. Lexical Structure** — tokens, comments, identifiers, literals, keywords
   - [ ] **4. Types & Values** — what data types EXRAIL supports
   - [ ] **5. Variables & Scoping** — declaration, assignment, scope rules
   - [ ] **6. Expressions** — operators, precedence, literals, function calls
   - [ ] **7. Statements & Control Flow** — if/else, loops, blocks, conditionals
   - [ ] **8. Procedures / Functions** — definition, parameters, return
   - [ ] **9. Built-in Commands** — comprehensive reference of all DCC-EX EXRAIL commands
   - [ ] **10. EXRAIL to DCC Binding** — how EXRAIL commands map to DCC concepts (turnouts, sensors, etc.)
   - [ ] **11. Runtime Model** — execution model, event loop, state management
   - [ ] **12. CommandStation-EX Implementation Notes** — quirks, deviations, architecture from codebase
   - [ ] **13. EX-Controller Integration** — plugin support, deployment, API surface
   - [ ] **14. Rail Codegen Considerations** — implications for the Rail → EXRAIL compiler backend

2. **Write each section** — synthesize from Waves 1, 3, and 4 research:
   - Grammar rules are authoritative (reverse-engineered from C++ parser)
   - Semantics are validated against runtime behavior
   - Annotations explain edge cases and implementation details
   - Code examples illustrate each construct

3. **Review pass** — check for:
   - Completeness: all constructs documented
   - Accuracy: grammar matches C++ parser
   - Consistency: no contradictions between sections

**Deliverables:**
- Final document: `research/exrail-spec.md`
- Section completion checklist (all sections marked `[x]`)

**Verify:** All sections in checklist are marked complete. Grammar passes cross-validation against CommandStation-EX parser code.

---

## Wave Dependency Graph

```
Wave 1 (syntax research) ──────────────┐
                                       ├──→ Wave 5 (document assembly)
Wave 2 (clone + map) ──→ Wave 3 (deep-dive) ──┘
                                       │
Wave 4 (EX-Controller) ───────────────┘
```

Waves 1, 2, and 4 can run in parallel.
Wave 3 depends on Wave 2 (needs the cloned repo).
Wave 5 depends on Waves 1, 3, and 4 (needs all research findings).

## Verification Gates

1. All research waves produce their deliverables (notes, maps, grammar, runtime doc)
2. Final document has all 14 sections marked complete
3. EBNF grammar cross-validated against CommandStation-EX parser source
4. Every language construct has at least one code example
5. Edge cases and quirks are documented (not swept under the rug)

## Constraints (from D-05)

- No DCC hardware signal protocol research
- No legacy EXRAIL v1/v2 research
- No WiThrottle, JMRI, or Engine Driver research
- EX-Controller research IS in scope (per D-05 exception)

## Acceptance Checklist (from D-04)

- [ ] Grammar overview section written
- [ ] Each EXRAIL construct documented with EBNF
- [ ] Variable system documented
- [ ] Control flow documented
- [ ] Built-in commands listed and described
- [ ] Error handling in EXRAIL documented
- [ ] Runtime model described
- [ ] CommandStation implementation notes
- [ ] EX-Controller integration findings
- [ ] Codegen considerations for Rail

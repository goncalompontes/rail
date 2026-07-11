## Iteration 1

Status: complete
Steps completed:
1. Wave 1: Parser — added if/else branch to atom_parser_inner() in expr.rs
2. Wave 2: Codegen — added HirExprKind::If arm with NotYetSupported for runtime conditions
3. Wave 3: Tests — un-ignored 2 if-related type checker tests

Verification: PASS
- 201 rail-core tests + 5 rail-cli tests = 206 total, 0 failures
- `if true { 42 } else { 0 }` compiles through full pipeline successfully
- Runtime conditions correctly produce NotYetSupported error
- cargo build clean, cargo doc 0 warnings

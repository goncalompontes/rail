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
Audit common traits and documentation in the rail compiler at /home/pontes/rail per the Rust API Guidelines.

### C-COMMON-TRAITS
Check if public types implement all applicable traits: Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug, Display, Default.

Focus on key types:
- `TempId` — has Debug, Clone, Copy, PartialEq, Eq, Hash? Missing any?
- `TyKind` — has Debug, Clone, PartialEq? Missing Eq, Hash?
- `TypeError`, `TypeErrorKind` — has Debug? Missing any?
- `HirProgram`, `HirItem` — has Debug? (recently added)
- `MirProgram`, `Cfg`, `BasicBlock`, `Instruction`, `Op`, `Value` — all have Debug, Clone?
- `CompileError`, `CompileOutput` — has Debug? Missing Display?
- `LowerError` — has Debug, Display, Error? Good practice.
- `OptimizeError` — has Debug?
- `BlockId` — slotmap key, has Debug, PartialEq, Eq, Hash?
- `Spur` — from lasso, has all traits?

### C-GOOD-ERR — Error types
- All error types should implement `std::error::Error` (which requires Debug + Display)
- Should be Send + Sync
- Should never use `()` as error type
- Check: CompileError, ResolutionError, TypeError, LowerError, OptimizeError

### C-CRATE-DOC — Crate-level docs
- `lib.rs` should have thorough doc comments with examples
- Does it?

### C-FAILURE — Failure documentation
- Public functions returning Result should document `# Errors`
- Public functions that can panic should document `# Panics`
- Check recent additions

### C-METADATA — Cargo metadata
- Check `rail-core/Cargo.toml` for: authors, description, license, repository, keywords, categories
- Check `railc/Cargo.toml` for same

### C-DEBUG — Debug coverage
- All PUBLIC types should derive or implement Debug
- Find any public types missing Debug

For each finding, return: file, line, guideline code, current state, suggested fix.

---

ASSISTANT:
I'll start by exploring the project structure and then systematically audit each guideline.

---

ASSISTANT:
Let me use codegraph to map all the key types mentioned, and read the Cargo.toml files and source files in parallel.

---

ASSISTANT:
Now let me read the remaining key files to check all types.

---

ASSISTANT:
Now let me check the Error trait implementations and look for public types missing Debug.

---

ASSISTANT:
Let me search for Error trait impls on the remaining error types and check a few more things.

---

ASSISTANT:
Let me verify a few remaining details.

---

ASSISTANT:
Now I have all the data needed. Let me compile the complete audit.

---

ASSISTANT:
## Audit: Rust API Guidelines Compliance for `rail-core`

---

### C-COMMON-TRAITS — Common traits on key public types

| Type | Derive/Impl | Missing | File:Line |
|---|---|---|---|
| **TempId** | `Debug, Clone, Copy, PartialEq, Eq, Hash` | — | `mir.rs:19` |
| **TyKind** | `Debug, Clone, PartialEq` | **Eq, Hash** | `type_check.rs:46` |
| **TypeError** | `Debug` (+ Display) | **Clone, Error** | `type_check.rs:157` |
| **TypeErrorKind** | `Debug` | **Clone** | `type_check.rs:264` |
| **HirProgram** | `Debug` | **Clone** | `hir.rs:16-17` |
| **HirItem** | `Debug` | **Clone** | `hir.rs:22-23` |
| **HirBlock** | `Debug` | **Clone** | `hir.rs:46-48` |
| **HirStmt** | `Debug` | **Clone** | `hir.rs:52-54` |
| **HirExpr** | `Debug` | **Clone** | `hir.rs:69-70` |
| **HirExprKind** | `Debug` | **Clone** | `hir.rs:76-77` |
| **MirProgram** | `Debug, Clone` | — | `mir.rs:109-110` |
| **Cfg** | `Debug, Clone` | — | `mir.rs:101-102` |
| **BasicBlock** | `Debug, Clone` | — | `mir.rs:94-95` |
| **Instruction** | `Debug, Clone` | — | `mir.rs:67-68` |
| **Op** | `Debug, Clone` | **PartialEq** (for testing) | `mir.rs:32-33` |
| **Value** | `Debug, Clone` | **PartialEq** (for testing) | `mir.rs:23-24` |
| **Terminator** | `Debug, Clone` | **PartialEq** (for testing) | `mir.rs:74-75` |
| **CompileError** | `Debug` (+ Display) | **Error, Clone** | `session.rs:42-43` |
| **CompileOutput** | *(none)* | **Debug, Clone** | `session.rs:34` |
| **LowerError** | `Debug, Display, Error` | — ✅ | `mir.rs:118-143` |
| **OptimizeError** | `Debug` | **Display, Error** | `passes/mod.rs:130-131` |
| **BlockId** | `Copy, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Debug` | — ✅ (slotmap) | `mir.rs:88-91` |
| **Spur** (lasso) | `Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug` | — ✅ | *(lasso crate)* |
| **ResolutionError** | `Debug` (+ Display) | **Error, Clone** | `resolution.rs:79-82` |
| **ResolutionErrorKind** | `Debug` | **Clone** | `resolution.rs:84-85` |
| **ResolvedDef** | `Debug, Clone, Copy, PartialEq, Eq` | — ✅ | `resolution.rs:55-56` |
| **NodeId** | `Debug, Clone, Copy, PartialEq, Eq, Hash` | — ✅ | `parser/mod.rs:57-58` |
| **ModuleData** | `Debug` | **Clone** | `resolution.rs:67-68` |

**Assessment:** The HIR types and TypeOutput/TypeError are missing `Clone` which makes them harder to use in side-tables and passes that need to keep copies. `Op`, `Value`, and `Terminator` should get `PartialEq` to enable test assertions. `TyKind` missing `Eq` and `Hash` prevents using interned types in `HashSet`/`HashMap` keys directly (though the type interner handles dedup via manual hashing — `hash_tykind` fn at line 87).

---

### C-GOOD-ERR — Error type completeness

| Error Type | Debug | Display | `std::error::Error` | Send+Sync |
|---|---|---|---|---|
| **LowerError** | ✅ | ✅ | ✅ | ✅ auto |
| **CompileError** | ✅ | ✅ | **❌** | ✅ auto |
| **ResolutionError** | ✅ | ✅ | **❌** | ✅ auto |
| **TypeError** | ✅ | ✅ | **❌** | ✅ auto |
| **OptimizeError** | ✅ | **❌** | **❌** | ✅ auto |

**Finding:** Only `LowerError` implements `std::error::Error`. The other 4 error types should impl `std::error::Error` (trivial blanket impl since all already have `Debug + Display`). `OptimizeError` additionally needs `Display`.

Also note: `CompileError` wraps `ResolutionError` and `TypeError` — the `Error` impl should forward `source()`.

**Suggested fix pattern:**
```rust
// For CompileError:
impl std::error::Error for CompileError<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CompileError::Resolution(e) => Some(e),
            CompileError::TypeCheck(e) => Some(e),
        }
    }
}
// For simple enums without inner errors:
impl std::error::Error for OptimizeError {}
```

---

### C-CRATE-DOC — Crate-level documentation

**File:** `rail-core/src/lib.rs` (20 lines)

**Current state:** No doc-comment (`//!`) on the crate. The file contains only lint attributes and `pub mod` declarations.

```rust
// Enable pedantic clippy lints for high code quality
#![warn(clippy::pedantic)]
...
pub mod ast;
pub mod interner;
...
```

**Suggested fix:** Add a crate-level doc comment:
```rust
//! Rail compiler core library.
//!
//! `rail-core` compiles Rail DSL programs to EXRAIL for DCC-EX
//! CommandStation model railroad automation. It provides the full
//! compilation pipeline: lexing, parsing, name resolution, type
//! checking, HIR/MIR lowering, optimization, and code generation.
//!
//! # Architecture
//! ...
//!
//! # Quick start
//! ...example...
```

**`railc/src/lib.rs`** also has no crate-level docs and no meaningful public API (just a stub `add` function). This appears intentionally incomplete.

---

### C-FAILURE — `# Errors` and `# Panics` documentation

| Function | `# Errors` | `# Panics` | File:Line |
|---|---|---|---|
| `Session::compile` | ✅ | ✅ | `session.rs:84,87` |
| `MirLower::lower` | ✅ | — | `mir.rs:210` |
| `CallGraph::build` | — | ✅ | `passes/mod.rs:29` |
| `CallGraph::topological_sort` | ✅ | — | `passes/mod.rs:61` |
| `DisplayWith::fmt_with` | ✅ | — | `pretty.rs:16` |

**Finding:** Coverage is adequate for the public API surface. Some `#[must_use]` functions (like `MirLower::new`, `Session::new`, `reachable_from`) lack full doc comments but aren't required by C-FAILURE. `CallGraph::build` documents its panic correctly.

---

### C-METADATA — Cargo metadata

**`rail-core/Cargo.toml`:**
| Field | Value | Missing? |
|---|---|---|
| `name` | `rail-core` | — |
| `version` | `0.0.0` | — |
| `edition` | `2024` | — |
| `authors` | — | **❌ missing** |
| `description` | — | **❌ missing** |
| `license` | — | **❌ missing** |
| `repository` | — | **❌ missing** |
| `keywords` | — | **❌ missing** |
| `categories` | — | **❌ missing** |

**`railc/Cargo.toml`:**
| Field | Value | Missing? |
|---|---|---|
| `name` | `railc` | — |
| `version` | `0.0.0` | — |
| `edition` | `2024` | — |
| `authors` | — | **❌ missing** |
| `description` | — | **❌ missing** |
| `license` | — | **❌ missing** |
| `repository` | — | **❌ missing** |
| `keywords` | — | **❌ missing** |
| `categories` | — | **❌ missing** |

**Suggested fix** for both:
```toml
authors = ["your-name <email>"]
description = "Rail DSL compiler — compile Rail programs to EXRAIL for DCC-EX CommandStation"
license = "MIT OR Apache-2.0"
repository = "https://github.com/username/rail"
keywords = ["model-railroad", "dcc-ex", "compiler", "dsl"]
categories = ["compilers", "embedded-development"]
```

---

### C-DEBUG — Debug coverage on public types

**Public types missing `Debug`:**

| Type | File:Line | Current derives |
|---|---|---|
| `CompileOutput` | `session.rs:34` | *(none)* |
| `Session` | `session.rs:62` | *(none)* — unit struct |
| `NodeIdGen` | `parser/mod.rs:66` | `Clone` |
| `ParseState` | `parser/mod.rs:96` | *(none, manual Clone)* |
| `TypeInterner` | `type_check.rs:114` | *(none)* |
| `TypeChecker` | `type_check.rs:337` | *(none)* |
| `Resolver` | `resolution.rs:159` | *(none)* |
| `PrettyCtx` | `pretty.rs:21` | *(none)* |
| `CallGraph` | `passes/mod.rs:19` | *(none)* |

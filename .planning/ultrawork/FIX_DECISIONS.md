# Fix Decisions — Recode Pipeline UltraWork

## Fix (26 items)

### Parser
| ID | Finding | Priority |
|----|---------|----------|
| F-02 | Float literals unparseable — add float token + parser branch | MEDIUM |
| F-03 | Add error recovery (`recover()` combinators) to parsers | MEDIUM |
| F-04 | Add missing arithmetic operators `*`, `/`, `%` | LOW |

### Name Resolution
| ID | Finding | Priority |
|----|---------|----------|
| F-07 | Wildcard imports skip visibility checks — filter non-pub items | HIGH |
| F-08 | No import name conflict detection — add to insert_import | HIGH |

### Type Checker
| ID | Finding | Priority |
|----|---------|----------|
| F-11 | `ReturnTypeMismatch` never raised — compare inferred vs declared return type | HIGH |
| F-12 | Add comprehensive type checker tests (error + success paths) | HIGH |
| F-13 | Silent `ResolvedKind` loss for unrecognized device methods — add fallback | MEDIUM |
| F-14 | Misleading `TypeMismatch` error — add dedicated variant or fix message | LOW |

### Diagnostics
| ID | Finding | Priority |
|----|---------|----------|
| F-15 | Add `From<CompileError>` / `From<LowerError>` for `Diagnostic` | CRITICAL |
| F-16 | Add `Display` impls for all recode error types (CompileError, LowerError, all Kind enums) | CRITICAL |
| F-17 | Convert resolution freeform string diagnostics to structured `CompileErrorKind::UnresolvedName` | HIGH |
| F-19 | Use notes infrastructure at all error sites | MEDIUM |
| F-20 | Convert HW allocation `Vec<String>` errors to proper structured `LowerError` types | MEDIUM |

### HIR
| ID | Finding | Priority |
|----|---------|----------|
| F-23 | Composite method bodies not type-checked or lowered — add both passes | HIGH |
| F-24 | Named field ref silent fallback — emit diagnostic on resolution failure | MEDIUM |

### Optimizer
| ID | Finding | Priority |
|----|---------|----------|
| F-26 | Remove outdated specialize.rs TODO comment block (6 items all implemented) | LOW |
| F-27 | const_fold `ctx.env[bind]` panics on param BindRef — use `.get()` instead | CRITICAL |
| F-28 | Delete dead `recode/const_fold.rs` (745 lines, commented out in mod.rs) | LOW |

### EXRAIL Lowering
| ID | Finding | Priority |
|----|---------|----------|
| F-30 | `UnloweredDevice` never emitted — replace silent `continue` with error push | HIGH |
| F-31 | `UnlowerableExpression` never emitted — use variant instead of hardcoded string | MEDIUM |
| F-32 | DCC address lost in Loco→Roster lowering — extract fields[0] as DccAddress | HIGH |
| F-33 | Field extraction silently returns defaults — push LowerError on failure | MEDIUM |
| F-34 | Loco intrinsics use implicit loco — map to ExplicitLocoCommand with loco_map | MEDIUM |
| F-35 | `launch`/`fork`/`send` emit NotYetSupported — add lowering support | HIGH |

### Code Quality
| ID | Finding | Priority |
|----|---------|----------|
| F-39 | Delete dead `recode/const_fold.rs` (same as F-28) | LOW |
| F-40 | Add missing `#[must_use]` on store methods (11 missing) | LOW |

## Defer (8 items)
F-01 (if/else parsing), F-05 (actor/state namespace), F-10 (super/relative paths), F-21 (CLI integration), F-25 (HirBuilder panics), F-29 (MonoCtx O(n) cache), F-36 (SignalH variant), F-37 (RecodeSession entry point)

## Ignore (5 items)
F-06 (no circular import bug — design is flat pass), F-09 (scope-based type resolution — not needed), F-18 (TcResult<()> — intentional pattern), F-22 (call graph block — caller responsibility), F-38 (stdlib loading — removed from design)

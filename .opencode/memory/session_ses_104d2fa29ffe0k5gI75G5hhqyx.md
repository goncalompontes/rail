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
Append the following entry to `/home/pontes/rail/.codebase/FAILURES.json`. If the file doesn't exist, create it as a JSON array with this entry.

```json
{
  "id": "F-01",
  "type": "bug",
  "description": "pedantic clippy lints not enabled — 138 warnings present across rail-core",
  "affected_paths": [
    "rail-core/src/ast.rs",
    "rail-core/src/lib.rs",
    "rail-core/src/optimizer/mir.rs",
    "rail-core/src/optimizer/passes/cfg.rs",
    "rail-core/src/optimizer/passes/dce.rs",
    "rail-core/src/optimizer/passes/fold.rs",
    "rail-core/src/optimizer/passes/ip.rs",
    "rail-core/src/optimizer/passes/mod.rs",
    "rail-core/src/parser/expr.rs",
    "rail-core/src/pretty.rs",
    "rail-core/src/semantic/resolution.rs",
    "rail-core/src/semantic/session.rs",
    "rail-core/src/semantic/type_check.rs",
    "rail-core/clippy.toml",
    "clippy.toml"
  ],
  "root_cause": "Missing clippy.toml config and pedantic lint attribute in lib.rs. No lint enforcement in CI or development workflow.",
  "fix_applied": "Created clippy.toml workspace + rail-core configs, enabled #![warn(clippy::pedantic)] in lib.rs, auto-fixed ~104 warnings with clippy --fix, manually fixed 34 remaining (doc sections, must_use, match arms, wildcards, underscore bindings).",
  "regression_test": "cargo clippy -p rail-core passes with 0 warnings",
  "resolved_at": "2026-06-24T19:45:00Z"
}
```

Make sure the file is a valid JSON array. If it already exists with content, append this entry to the array.

---

ASSISTANT:
Created `/home/pontes/rail/.codebase/FAILURES.json` as a JSON array with the `F-01` entry.
</conversation_update>

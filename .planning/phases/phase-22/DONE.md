# Phase 22 — Device Fields + Init Expression HIR

**Completed:** 2026-07-09T12:13:00Z
**Completed by:** fd-done
**Prior status:** verified
**Steps complete:** Wave 1 (Data model), Wave 2 (Type checker), Wave 3 (HIR), Wave 4 (Verification)

## Verification

✅ /fd-verify ran — all checks passed before closing

## Codebase Mapping

✅ Codebase mapping refreshed (status: fresh)

## Changed Files

- `rail-core/src/recode/ty.rs` — DeviceDef.fields added
- `rail-core/src/recode/env.rs` — DEVICE_TYPES extended with constructor params, register_builtins updated
- `rail-core/src/recode/store.rs` — Test DeviceDef constructions updated
- `rail-core/src/recode/error.rs` — DuplicateFieldName error variant added
- `rail-core/src/recode/ctx.rs` — init_fields() helper added
- `rail-core/src/recode/typechecker.rs` — infer_init_expr refactored (device validation, duplicate detection, Inline fix, FieldValue::Ref resolution recording, missing field detection)
- `rail-core/src/recode/hir.rs` — InitBody struct, HirProgram.init_bodies, build_init_body/init_expr/field_value methods

## Next Steps

- Run `/fd-status` to see the full project state
- Run `/fd-new-feature` or increment the phase to start the next feature

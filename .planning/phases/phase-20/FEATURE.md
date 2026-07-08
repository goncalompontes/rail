# Feature: add the new loco and call semantics in the parser

**Phase:** 20
**Created:** 2026-07-07
**Status:** defined

## Description

Implement the full loco and call semantics in the parser and recode pipeline:
- Route/automation syntax: `route name = "desc" { }` / `automation name = "desc" { }` (add identifier name)
- Implicit `loco` binding in scope for all sequence types (proc/route/automation)
- `fork expr()` — async call, shared loco (START_SHARED)
- `send expr name()` — async call with specific loco (SENDLOCO)
- Sync calls via normal syntax: `my_seq()`
- All async calls (launch/fork/send) monomorphized at compile time
- Wire `loco` injection through the recode resolver

## Acceptance Criteria

(to be defined in /fd-discuss)

## Out of Scope

(to be defined in /fd-discuss)

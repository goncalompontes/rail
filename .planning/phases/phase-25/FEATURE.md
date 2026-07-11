# Feature: inline pass

**Phase:** 25
**Created:** 2026-07-10
**Status:** defined

## Description

Implement the inline pass for the HIR optimizer — replace `Call { callee, args }` expressions with the callee's inlined body when the callee is small and has a single call site. Requires expression ID rebasing (pool merge), parameter substitution for const args, and integration into the fixpoint loop in passes/mod.rs.

## Acceptance Criteria

(to be defined in /fd-discuss)

## Out of Scope

(to be defined in /fd-discuss)

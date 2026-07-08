# Feature: Intrinsic Emission Wiring

**Phase:** 18
**Created:** 2026-07-03
**Status:** defined

## Description

Wire intrinsic emission into the HIR→MIR lower (MirLower in `optimizer/mir.rs`) so that when the MIR builder encounters calls to known EXRAIL built-in commands, it emits `Op::IntrinsicCall` instead of `Op::Call`. This bridges the gap between the Rail frontend and the EXRAIL codegen backend, enabling the full Rail source → EXRAIL pipeline.

## Acceptance Criteria

(to be defined)

## Out of Scope

(to be defined)

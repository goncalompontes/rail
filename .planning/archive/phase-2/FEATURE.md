# Feature: "rustc-like interned types + dedicated error type"

**Phase:** 2
**Created:** 2026-06-24T04:00:00Z
**Status:** defined

## Description

Refactor the type checker to use rustc-like data structures:
- Replace `String`-based type representation with a proper interned `TyKind` enum
- Replace `CompileError.message: String` with a dedicated error type
- Approximate rustc's pattern of interned types (Ty/TyKind) rather than passing Strings around

## Acceptance Criteria

(to be defined in /fd-discuss)

## Out of Scope

(to be defined in /fd-discuss)

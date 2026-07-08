# Feature: implement the DeviceDef builtin system

**Phase:** 21
**Created:** 2026-07-08
**Status:** defined

## Description

Implement the DeviceDef builtin system for EXRAIL hardware device types. Replace the stdlib `.rail` file approach with compiler-registered builtins: DeviceKind enum, DeviceDef struct with methods as ProcDef entries, Ty::Device variant, and register_builtins() in Env that injects type names, constructor procs, and method definitions into every module's namespace.

## Acceptance Criteria

(to be defined)

## Out of Scope

(to be defined)

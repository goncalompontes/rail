"""Semantic state tracking for Rail program generation."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Optional


@dataclass
class Ty:
    """A semantic type."""
    name: str

    def __repr__(self) -> str:
        return self.name

    def __hash__(self) -> int:
        return hash(self.name)

    def __eq__(self, other: object) -> bool:
        return isinstance(other, Ty) and self.name == other.name


@dataclass
class ProcSig:
    """Signature of a procedure."""
    name: str
    params: list[tuple[str, Ty]] = field(default_factory=list)
    ret: Optional[Ty] = None


@dataclass
class CompositeDef:
    """A composite type definition."""
    name: str
    fields: dict[str, Ty] = field(default_factory=dict)
    methods: dict[str, ProcSig] = field(default_factory=dict)


class SemanticContext:
    """Tracks all semantic state during program generation.

    Maintains variable scopes, procedure signatures, composite type
    definitions, device methods, and actor state information.
    """

    BUILTIN_TYPES = {"Int", "Bool", "String", "Float", "Char"}

    DEVICE_TYPES: dict[str, dict] = {
        "pin_turnout": {
            "fields": {"pin": "Int"},
            "methods": {
                "throw": ProcSig("throw", []),
                "close": ProcSig("close", []),
            },
        },
        "dcc_turnout": {
            "fields": {"addr": "Int", "subaddr": "Int"},
            "methods": {
                "throw": ProcSig("throw", []),
                "close": ProcSig("close", []),
            },
        },
        "servo_turnout": {
            "fields": {"pin": "Int", "active": "Int", "inactive": "Int", "profile": "String"},
            "methods": {
                "throw": ProcSig("throw", []),
                "close": ProcSig("close", []),
            },
        },
        "virtual_turnout": {
            "fields": {},
            "methods": {
                "throw": ProcSig("throw", []),
                "close": ProcSig("close", []),
            },
        },
        "signal": {
            "fields": {"red": "Int", "amber": "Int", "green": "Int"},
            "methods": {
                "red": ProcSig("red", []),
                "green": ProcSig("green", []),
                "amber": ProcSig("amber", []),
            },
        },
        "dcc_signal": {
            "fields": {"addr": "Int", "subaddr": "Int"},
            "methods": {
                "red": ProcSig("red", []),
                "green": ProcSig("green", []),
                "amber": ProcSig("amber", []),
            },
        },
        "servo_signal": {
            "fields": {"pin": "Int", "red": "Int", "amber": "Int", "green": "Int"},
            "methods": {
                "red": ProcSig("red", []),
                "green": ProcSig("green", []),
                "amber": ProcSig("amber", []),
            },
        },
        "sensor": {
            "fields": {"pin": "Int"},
            "methods": {
                "wait": ProcSig("wait", []),
            },
        },
        "loco": {
            "fields": {"addr": "Int"},
            "methods": {
                "forward": ProcSig("forward", [("speed", Ty("Int"))]),
                "reverse": ProcSig("reverse", [("speed", Ty("Int"))]),
                "stop": ProcSig("stop", []),
                "set_speed": ProcSig("set_speed", [("speed", Ty("Int"))]),
                "function_on": ProcSig("function_on", [("n", Ty("Int"))]),
                "function_off": ProcSig("function_off", [("n", Ty("Int"))]),
            },
        },
        "roster": {
            "fields": {"id": "Int", "name": "String", "func_map": "String"},
            "methods": {},
        },
    }

    # Intrinsic procedures that are always available
    INTRINSIC_PROCS: dict[str, ProcSig] = {
        "throw": ProcSig("throw", [("id", Ty("Int"))]),
        "close": ProcSig("close", [("id", Ty("Int"))]),
        "toggle": ProcSig("toggle", [("id", Ty("Int"))]),
        "fwd": ProcSig("fwd", [("id", Ty("Int"))]),
        "rev": ProcSig("rev", [("id", Ty("Int"))]),
        "speed": ProcSig("speed", [("id", Ty("Int")), ("value", Ty("Int"))]),
        "red": ProcSig("red", [("id", Ty("Int"))]),
        "green": ProcSig("green", [("id", Ty("Int"))]),
        "amber": ProcSig("amber", [("id", Ty("Int"))]),
        "set": ProcSig("set", [("id", Ty("Int"))]),
        "reset": ProcSig("reset", [("id", Ty("Int"))]),
        "delay": ProcSig("delay", [("ms", Ty("Int"))]),
        "wait": ProcSig("wait", [("id", Ty("Int"))]),
    }

    def __init__(self) -> None:
        self.scopes: list[dict[str, Ty]] = [{}]  # global scope
        self.procs: dict[str, ProcSig] = dict(self.INTRINSIC_PROCS)
        self.composites: dict[str, CompositeDef] = {}
        self.states: set[str] = set()
        self.comp_name: Optional[str] = None  # current composite being defined
        self.in_actor: bool = False
        self.defined_procs_at_top: list[str] = []
        # Type of the last expression/variable being tracked
        self._last_expr_type: Optional[Ty] = None

    # --- Scope management ---

    def enter_scope(self) -> None:
        self.scopes.append({})

    def exit_scope(self) -> None:
        if len(self.scopes) > 1:
            self.scopes.pop()

    def define_var(self, name: str, ty: Ty) -> None:
        self.scopes[-1][name] = ty

    def lookup_var(self, name: str) -> Optional[Ty]:
        for scope in reversed(self.scopes):
            if name in scope:
                return scope[name]
        return None

    def has_var(self, name: str) -> bool:
        return self.lookup_var(name) is not None

    def get_all_var_names(self) -> list[str]:
        names: set[str] = set()
        for scope in reversed(self.scopes):
            names.update(scope.keys())
        return sorted(names)

    # --- Procedure tracking ---

    def define_proc(self, sig: ProcSig) -> None:
        self.procs[sig.name] = sig

    def lookup_proc(self, name: str) -> Optional[ProcSig]:
        return self.procs.get(name)

    def get_all_proc_names(self) -> list[str]:
        return sorted(self.procs.keys())

    # --- Composite tracking ---

    def define_composite(self, defn: CompositeDef) -> None:
        self.composites[defn.name] = defn

    def lookup_composite(self, name: str) -> Optional[CompositeDef]:
        return self.composites.get(name)

    def get_all_composite_names(self) -> list[str]:
        return sorted(self.composites.keys())

    # --- State tracking ---

    def define_state(self, name: str) -> None:
        self.states.add(name)

    def has_state(self, name: str) -> bool:
        return name in self.states

    def get_all_state_names(self) -> list[str]:
        return sorted(self.states)

    def reset_states(self) -> None:
        self.states.clear()

    # --- Type resolution ---

    def is_known_type(self, name: str) -> bool:
        return (
            name in self.BUILTIN_TYPES
            or name in self.composites
            or name in self.DEVICE_TYPES
        )

    def get_all_type_names(self) -> list[str]:
        types = list(self.BUILTIN_TYPES)
        types.extend(self.composites.keys())
        types.extend(self.DEVICE_TYPES.keys())
        return sorted(types)

    def get_type_fields(self, type_name: str) -> dict[str, str]:
        """Get field names and their type names for a given type."""
        if type_name in self.DEVICE_TYPES:
            return dict(self.DEVICE_TYPES[type_name]["fields"])
        comp = self.composites.get(type_name)
        if comp:
            return {k: v.name for k, v in comp.fields.items()}
        return {}

    def get_type_methods(self, type_name: str) -> dict[str, ProcSig]:
        """Get method signatures for a given type."""
        if type_name in self.DEVICE_TYPES:
            return dict(self.DEVICE_TYPES[type_name]["methods"])
        comp = self.composites.get(type_name)
        if comp:
            return dict(comp.methods)
        return {}

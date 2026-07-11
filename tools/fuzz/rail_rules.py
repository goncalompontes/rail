"""Rail-specific semantic rule overrides for program generation.

Each handler function receives the generator instance and returns
a string of generated source code. Handlers replace the generic
CFG walker for their specific rule, enabling semantic awareness.
"""

from __future__ import annotations

from typing import TYPE_CHECKING, Optional

from semantic_context import CompositeDef, ProcSig, Ty

if TYPE_CHECKING:
    from fuzz import RailFuzzGenerator


KEYWORDS = {
    "actor", "and", "automation", "composite", "const", "do", "else",
    "false", "for", "fork", "if", "impl", "import", "intrinsic", "launch",
    "layout", "let", "new", "not", "on", "or", "pin", "proc", "pub",
    "route", "send", "start", "state", "startup", "true",
}

# Intrinsic names for the #[intrinsic(Name)] attribute
INTRINSIC_NAMES = [
    "Throw", "Close", "Toggle", "Fwd", "Rev", "Speed",
    "Red", "Green", "Amber", "Set", "Reset", "Delay", "Wait",
]


def _fresh_ident(gen: RailFuzzGenerator) -> str:
    """Generate a fresh identifier that doesn't shadow keywords or existing names."""
    for _ in range(100):
        name = gen._random_identifier()
        if name not in KEYWORDS:
            return name
    return f"x{gen.rng.randint(1000, 9999)}"


def _random_known_type(gen: RailFuzzGenerator) -> str:
    """Pick a random type name from all known types."""
    return gen.rng.choice(gen.semantic.get_all_type_names())


def _random_existing_var(gen: RailFuzzGenerator) -> Optional[str]:
    """Pick a random in-scope variable name, or None if none exist."""
    names = gen.semantic.get_all_var_names()
    if not names:
        return None
    return gen.rng.choice(names)


# ─── Rule Handlers ───────────────────────────────────────────────


def handle_identifier(gen: RailFuzzGenerator) -> str:
    """Generate an identifier: fresh name if in definition position,
    otherwise reference an existing variable or generate a new one."""
    # Check context flags
    if gen._defining_name:
        # Definition site: always generate fresh
        return _fresh_ident(gen)

    if gen._state_target:
        # State transition target: pick from declared states
        states = gen.semantic.get_all_state_names()
        if states and gen.rng.random() < gen.validity:
            return gen.rng.choice(states)
        return _fresh_ident(gen)

    # Use site: prefer existing variables, sometimes generate undefined
    existing = gen.semantic.get_all_var_names()
    if existing and gen.rng.random() < gen.validity:
        return gen.rng.choice(existing)
    return _fresh_ident(gen)


def handle_type(gen: RailFuzzGenerator) -> str:
    """Generate a type reference from known types."""
    if gen.rng.random() < gen.validity:
        return _random_known_type(gen)
    # Sometimes generate a potentially undefined type
    if gen.rng.random() < 0.5:
        return _random_known_type(gen)
    return _fresh_ident(gen)


def handle_path_ident(gen: RailFuzzGenerator) -> str:
    """Generate a path identifier (possibly qualified)."""
    # Most of the time, just a simple identifier
    if gen.rng.random() < 0.7:
        return handle_identifier(gen)

    # Generate a qualified path: module::name
    parts = []
    for _ in range(gen.rng.randint(2, 3)):
        parts.append(_fresh_ident(gen))
    return "::".join(parts)


def handle_proc_definition(gen: RailFuzzGenerator) -> str:
    """Generate a procedure definition and register it in semantic context."""
    parts = []

    # Optional intrinsic attribute
    if gen.rng.random() < 0.15:
        intrinsic_name = gen.rng.choice(INTRINSIC_NAMES)
        parts.append(f"#[intrinsic({intrinsic_name})]")

    # Optional pub
    vis = ""
    if gen.rng.random() < 0.4:
        parts.append("pub")
        vis = "pub "

    # Proc name (fresh)
    name = _fresh_ident(gen)

    parts.append("proc")
    parts.append(name)
    parts.append("(")

    # Parameter list
    param_count = gen.rng.randint(0, 3)
    params: list[tuple[str, Ty]] = []

    # Enter scope for params + body
    gen.semantic.enter_scope()

    if param_count > 0:
        param_strs: list[str] = []
        for i in range(param_count):
            pname = _fresh_ident(gen)
            ptype_name = _random_known_type(gen)
            ptype = Ty(ptype_name)
            param_strs.append(f"{pname}: {ptype_name}")
            params.append((pname, ptype))
            gen.semantic.define_var(pname, ptype)
        parts.append(", ".join(param_strs))

    parts.append(")")

    # Optional return type
    ret_type: Optional[Ty] = None
    if gen.rng.random() < 0.3:
        ret_name = _random_known_type(gen)
        ret_type = Ty(ret_name)
        parts.append(f" -> {ret_name}")

    # Register proc
    sig = ProcSig(name=name, params=params, ret=ret_type)
    gen.semantic.define_proc(sig)
    gen.semantic.defined_procs_at_top.append(name)

    # Body block
    gen.current_depth += 1
    body = _gen_block(gen, allow_tail=False)
    gen.current_depth -= 1
    parts.append(body)

    gen.semantic.exit_scope()

    return " ".join(parts)


def handle_composite_definition(gen: RailFuzzGenerator) -> str:
    """Generate a composite type definition and register it."""
    parts = ["composite "]

    name = _fresh_ident(gen)
    parts.append(name)
    parts.append(" {")

    # Register the composite
    comp = CompositeDef(name=name)
    gen.semantic.define_composite(comp)

    # Save previous composite context
    prev_comp = gen.semantic.comp_name
    gen.semantic.comp_name = name

    # Generate 0-4 body items
    num_items = gen.rng.randint(0, 4)
    for _ in range(num_items):
        choice = gen.rng.random()
        if choice < 0.5:
            # Composite field
            fname = _fresh_ident(gen)
            ftype = _random_known_type(gen)
            comp.fields[fname] = Ty(ftype)
            parts.append(f"\n    {fname}: {ftype}")
        elif choice < 0.85:
            # Proc definition in composite (needs self param)
            gen.rng  # use rng for randomness
            pname = _fresh_ident(gen)
            gen.semantic.enter_scope()

            # Add self parameter
            gen.semantic.define_var("self", Ty(name))

            vis = ""
            if gen.rng.random() < 0.5:
                vis = "pub "

            param_count = gen.rng.randint(0, 2)
            params: list[tuple[str, Ty]] = []
            param_strs = ["self: " + name]
            for _ in range(param_count):
                pp = _fresh_ident(gen)
                pt = _random_known_type(gen)
                params.append((pp, Ty(pt)))
                param_strs.append(f"{pp}: {pt}")
                gen.semantic.define_var(pp, Ty(pt))

            ret_str = ""
            if gen.rng.random() < 0.2:
                ret_str = " -> " + _random_known_type(gen)

            gen.current_depth += 1
            body = _gen_block(gen, allow_tail=False)
            gen.current_depth -= 1

            sig = ProcSig(name=pname, params=params)
            comp.methods[pname] = sig

            parts.append(f"\n    {vis}proc {pname}({', '.join(param_strs)}){ret_str} {body}")
            gen.semantic.exit_scope()
        else:
            # Actor definition
            gen.current_depth += 1
            actor = handle_actor_definition(gen)
            gen.current_depth -= 1
            parts.append(f"\n    {actor}")

    parts.append("\n}")

    gen.semantic.comp_name = prev_comp

    return "".join(parts)


def handle_parameter_list(gen: RailFuzzGenerator) -> str:
    """Generate a parameter list with typed parameters."""
    count = gen.rng.randint(1, 4)
    param_strs: list[str] = []
    for _ in range(count):
        pname = _fresh_ident(gen)
        ptype = _random_known_type(gen)
        gen.semantic.define_var(pname, Ty(ptype))
        param_strs.append(f"{pname}: {ptype}")
    return ", ".join(param_strs)


def handle_binding_declaration(gen: RailFuzzGenerator) -> str:
    """Generate a top-level binding declaration and track the binding."""
    name = _fresh_ident(gen)

    choice = gen.rng.random()
    if choice < 0.4:
        # const expr
        gen.current_depth += 1
        expr = gen.generate("expression")
        gen.current_depth -= 1
        result = f"let {name} = const {expr}"
        gen.semantic.define_var(name, Ty("Int"))  # best guess
    elif choice < 0.7:
        # new Type(exprs)
        type_name = _random_known_type(gen)
        fields = gen.semantic.get_type_fields(type_name)
        arg_count = gen.rng.randint(0, min(3, len(fields)))
        args: list[str] = []
        for _ in range(arg_count):
            gen.current_depth += 1
            args.append(gen.generate("expression"))
            gen.current_depth -= 1
        result = f"let {name} = new {type_name}({', '.join(args)})"
        gen.semantic.define_var(name, Ty(type_name))
    else:
        # new Type { field: value, ... }
        type_name = _random_known_type(gen)
        fields = gen.semantic.get_type_fields(type_name)
        if fields and gen.rng.random() < 0.8:
            inits: list[str] = []
            for fname, ftype in list(fields.items())[:gen.rng.randint(1, len(fields))]:
                # Use existing var of matching type or fresh
                val = _random_existing_var(gen)
                if val is None:
                    val = _fresh_ident(gen)
                inits.append(f"{fname}: {val}")
            result = f"let {name} = new {type_name} {{ {', '.join(inits)} }}"
        else:
            result = f"let {name} = new {type_name} {{ }}"
        gen.semantic.define_var(name, Ty(type_name))

    return result


def handle_block_let(gen: RailFuzzGenerator) -> str:
    """Generate a block-level let binding."""
    name = _fresh_ident(gen)

    gen.current_depth += 1
    expr = gen.generate("expression")
    gen.current_depth -= 1

    gen.semantic.define_var(name, Ty("Int"))  # best guess for type
    return f"let {name} = {expr}"


def handle_postfix_expression(gen: RailFuzzGenerator) -> str:
    """Generate a postfix expression with semantically aware method/field access.

    Handles: atom (postfix_op)* where postfix_op can be:
    - proc_call(args)
    - .method(args)
    - .field
    """
    # Decide what kind of expression to generate
    choice = gen.rng.random()

    if choice < 0.3:
        # Simple atom (literal, identifier, parenthesized, block)
        return _gen_atom_with_type(gen)

    elif choice < 0.55:
        # Function call: known_proc(args)
        proc_names = gen.semantic.get_all_proc_names()
        if proc_names and gen.rng.random() < gen.validity:
            proc_name = gen.rng.choice(proc_names)
            sig = gen.semantic.lookup_proc(proc_name)
            if sig:
                args: list[str] = []
                for _pname, pty in sig.params:
                    gen.current_depth += 1
                    arg = _gen_expr_of_type(gen, pty)
                    gen.current_depth -= 1
                    args.append(arg)
                result = f"{proc_name}({', '.join(args)})"
                if sig.ret:
                    gen._last_expr_type = sig.ret
                return result
        # Fallback: identifier(args)
        ident = handle_identifier(gen)
        arg_count = gen.rng.randint(0, 2)
        args = []
        for _ in range(arg_count):
            gen.current_depth += 1
            args.append(gen.generate("expression"))
            gen.current_depth -= 1
        return f"{ident}({', '.join(args)})"

    elif choice < 0.75:
        # Method call: receiver.method(args)
        # Find a variable with a type that has methods
        vars_with_types: list[tuple[str, str]] = []
        for vname in gen.semantic.get_all_var_names():
            vty = gen.semantic.lookup_var(vname)
            if vty:
                methods = gen.semantic.get_type_methods(vty.name)
                if methods:
                    vars_with_types.append((vname, vty.name))

        if vars_with_types and gen.rng.random() < gen.validity:
            vname, vtype = gen.rng.choice(vars_with_types)
            methods = gen.semantic.get_type_methods(vtype)
            mname = gen.rng.choice(list(methods.keys()))
            msig = methods[mname]
            margs: list[str] = []
            for _pn, pt in msig.params:
                gen.current_depth += 1
                margs.append(_gen_expr_of_type(gen, pt))
                gen.current_depth -= 1
            return f"{vname}.{mname}({', '.join(margs)})"

        # Fallback: receiver.field(args) with random ident
        ident = _random_existing_var(gen) or _fresh_ident(gen)
        method = _fresh_ident(gen)
        arg_count = gen.rng.randint(0, 2)
        margs = []
        for _ in range(arg_count):
            gen.current_depth += 1
            margs.append(gen.generate("expression"))
            gen.current_depth -= 1
        return f"{ident}.{method}({', '.join(margs)})"

    else:
        # Field access: receiver.field
        vars_with_fields: list[tuple[str, str]] = []
        for vname in gen.semantic.get_all_var_names():
            vty = gen.semantic.lookup_var(vname)
            if vty:
                fields = gen.semantic.get_type_fields(vty.name)
                if fields:
                    vars_with_fields.append((vname, vty.name))

        if vars_with_fields and gen.rng.random() < gen.validity:
            vname, vtype = gen.rng.choice(vars_with_fields)
            fields = gen.semantic.get_type_fields(vtype)
            fname = gen.rng.choice(list(fields.keys()))
            return f"{vname}.{fname}"

        # Fallback
        ident = _random_existing_var(gen) or _fresh_ident(gen)
        fname = _fresh_ident(gen)
        return f"{ident}.{fname}"


def handle_state_entry(gen: RailFuzzGenerator) -> str:
    """Generate a state entry and register the state."""
    parts: list[str] = []

    # Optional 'start'
    if gen.rng.random() < 0.3:
        parts.append("start")

    parts.append("state")

    # State name (fresh)
    state_name = _fresh_ident(gen)
    gen.semantic.define_state(state_name)
    parts.append(state_name)

    # Generate transitions
    # Choose unconditional or conditional transitions
    is_conditional = gen.rng.random() < 0.4

    if is_conditional:
        # Multiple conditional transitions (at least 2)
        num_trans = gen.rng.randint(2, 3)
        for _ in range(num_trans):
            parts.append(_gen_conditional_transition(gen))
    else:
        # 1-2 unconditional transitions
        num_trans = gen.rng.randint(1, 2)
        for _ in range(num_trans):
            parts.append(_gen_unconditional_transition(gen))

    return " ".join(parts)


def handle_actor_definition(gen: RailFuzzGenerator) -> str:
    """Generate an actor definition with state tracking."""
    gen.semantic.in_actor = True
    gen.semantic.reset_states()

    parts = ["actor {"]

    # Generate 1-3 state entries
    num_states = gen.rng.randint(1, 3)
    for _ in range(num_states):
        gen.current_depth += 1
        entry = handle_state_entry(gen)
        gen.current_depth -= 1
        parts.append(f"\n    {entry}")

    parts.append("\n}")

    gen.semantic.in_actor = False
    return "".join(parts)


def handle_expression(gen: RailFuzzGenerator) -> str:
    """Generate an expression with optional if-else."""
    if gen.rng.random() < 0.15:
        # Generate if-else expression
        parts = ["if"]
        gen.current_depth += 1
        cond = gen.generate("expression")
        parts.append(cond)

        # If block
        if_block = _gen_block(gen, allow_tail=True)
        parts.append(if_block)

        # Optional else block
        if gen.rng.random() < 0.5:
            else_block = _gen_block(gen, allow_tail=True)
            parts.append(f"else {else_block}")
        gen.current_depth -= 1
        return " ".join(parts)

    # Regular expression (delegate to or_expression via postfix_expression)
    gen.current_depth += 1
    result = handle_postfix_expression(gen)
    gen.current_depth -= 1

    # Sometimes add binary operators
    if gen.current_depth < gen.max_depth and gen.rng.random() < 0.3:
        ops = ["or", "and", "==", "!=", "<", ">", "+", "-"]
        op = gen.rng.choice(ops)
        gen.current_depth += 1
        right = handle_postfix_expression(gen)
        gen.current_depth -= 1
        result = f"{result} {op} {right}"

    return result


def handle_atom(gen: RailFuzzGenerator) -> str:
    """Generate an atomic expression."""
    choice = gen.rng.random()

    if choice < 0.3:
        # Literal
        return _gen_literal(gen)
    elif choice < 0.6:
        # path_ident (variable reference)
        existing = _random_existing_var(gen)
        if existing and gen.rng.random() < gen.validity:
            return existing
        return _fresh_ident(gen)
    elif choice < 0.8:
        # Parenthesized expression
        gen.current_depth += 1
        expr = gen.generate("expression")
        gen.current_depth -= 1
        return f"({expr})"
    else:
        # Block expression
        gen.current_depth += 1
        block = _gen_block(gen, allow_tail=True)
        gen.current_depth -= 1
        return block


# ─── Helpers ────────────────────────────────────────────────────


def _gen_block(gen: RailFuzzGenerator, allow_tail: bool = True) -> str:
    """Generate a block { ... } with optional tail expression."""
    parts = ["{"]

    gen.semantic.enter_scope()

    # Statements
    num_stmts = gen.rng.randint(0, 3)
    for _ in range(num_stmts):
        stmt = _gen_statement(gen)
        if stmt:
            parts.append(f" {stmt}")

    # Optional tail expression
    if allow_tail and gen.rng.random() < 0.3:
        gen.current_depth += 1
        tail = gen.generate("expression")
        gen.current_depth -= 1
        parts.append(f" {tail}")

    gen.semantic.exit_scope()

    parts.append(" }")
    return "".join(parts)


def _gen_statement(gen: RailFuzzGenerator) -> str:
    """Generate a single statement."""
    choice = gen.rng.random()

    if choice < 0.35:
        # Expression statement
        gen.current_depth += 1
        expr = handle_postfix_expression(gen)
        gen.current_depth -= 1
        return f"{expr};"

    elif choice < 0.55:
        # Block-level let
        gen.current_depth += 1
        let_str = handle_block_let(gen)
        gen.current_depth -= 1
        return f"{let_str};"

    elif choice < 0.70:
        # Launch statement
        target = handle_identifier(gen)
        args: list[str] = []
        arg_count = gen.rng.randint(0, 2)
        for _ in range(arg_count):
            gen.current_depth += 1
            args.append(gen.generate("expression"))
            gen.current_depth -= 1
        return f"launch {target}({', '.join(args)});"

    elif choice < 0.82:
        # Fork statement
        target = handle_identifier(gen)
        args: list[str] = []
        arg_count = gen.rng.randint(0, 2)
        for _ in range(arg_count):
            gen.current_depth += 1
            args.append(gen.generate("expression"))
            gen.current_depth -= 1
        return f"fork {target}({', '.join(args)});"

    elif choice < 0.92:
        # Send statement
        target_expr = _random_existing_var(gen) or _fresh_ident(gen)
        proc_name = handle_identifier(gen)
        args: list[str] = []
        arg_count = gen.rng.randint(0, 2)
        for _ in range(arg_count):
            gen.current_depth += 1
            args.append(gen.generate("expression"))
            gen.current_depth -= 1
        return f"send {target_expr} {proc_name}({', '.join(args)});"

    else:
        # Nested block
        gen.current_depth += 1
        block = _gen_block(gen, allow_tail=True)
        gen.current_depth -= 1
        return block


def _gen_literal(gen: RailFuzzGenerator) -> str:
    """Generate a random literal value."""
    choice = gen.rng.random()
    if choice < 0.4:
        return str(gen.rng.randint(0, 999))
    elif choice < 0.6:
        return gen.rng.choice(["true", "false"])
    elif choice < 0.8:
        words = ["hello", "world", "test", "signal", "track", "main"]
        word = gen.rng.choice(words)
        return f'"{word}"'
    else:
        chars = "abcxyz"
        return f"'{gen.rng.choice(chars)}'"


def _gen_expr_of_type(gen: RailFuzzGenerator, ty: Ty) -> str:
    """Generate an expression that evaluates to the given type (best effort)."""
    # Try to find an in-scope variable of this type
    for vname in gen.semantic.get_all_var_names():
        vty = gen.semantic.lookup_var(vname)
        if vty and vty.name == ty.name:
            return vname

    # Generate an appropriate literal
    if ty.name == "Int":
        return str(gen.rng.randint(0, 999))
    elif ty.name == "Bool":
        return gen.rng.choice(["true", "false"])
    elif ty.name == "String":
        return f'"{gen.rng.choice(["hello", "test", "value"])}"'
    elif ty.name == "Char":
        return f"'{gen.rng.choice(['a', 'b', 'c'])}'"

    # Fallback: identifier
    return _fresh_ident(gen)


def _gen_atom_with_type(gen: RailFuzzGenerator) -> str:
    """Generate an atom and track its type if it's a variable reference."""
    choice = gen.rng.random()

    if choice < 0.3:
        result = _gen_literal(gen)
        gen._last_expr_type = None
        return result
    elif choice < 0.6:
        ident = _random_existing_var(gen)
        if ident is None:
            ident = _fresh_ident(gen)
            gen._last_expr_type = None
        else:
            gen._last_expr_type = gen.semantic.lookup_var(ident)
        return ident
    elif choice < 0.8:
        gen.current_depth += 1
        expr = gen.generate("expression")
        gen.current_depth -= 1
        gen._last_expr_type = None
        return f"({expr})"
    else:
        gen.current_depth += 1
        block = _gen_block(gen, allow_tail=True)
        gen.current_depth -= 1
        gen._last_expr_type = None
        return block


def _gen_unconditional_transition(gen: RailFuzzGenerator) -> str:
    """Generate an unconditional transition: => Target [do expr]."""
    parts = ["=>"]

    # Target state: use existing or fallback
    states = gen.semantic.get_all_state_names()
    target = gen.rng.choice(states) if states else _fresh_ident(gen)
    parts.append(target)

    # Optional do action
    if gen.rng.random() < 0.4:
        gen.current_depth += 1
        action = gen.generate("expression")
        gen.current_depth -= 1
        parts.append(f"do {action}")

    return " ".join(parts)


def _gen_conditional_transition(gen: RailFuzzGenerator) -> str:
    """Generate a conditional transition: on expr => Target [do expr]."""
    parts = ["on"]

    gen.current_depth += 1
    cond = gen.generate("expression")
    gen.current_depth -= 1
    parts.append(cond)
    parts.append("=>")

    states = gen.semantic.get_all_state_names()
    target = gen.rng.choice(states) if states else _fresh_ident(gen)
    parts.append(target)

    if gen.rng.random() < 0.3:
        gen.current_depth += 1
        action = gen.generate("expression")
        gen.current_depth -= 1
        parts.append(f"do {action}")

    return " ".join(parts)


# ─── Registry ────────────────────────────────────────────────────

def handle_source_file(gen: RailFuzzGenerator) -> str:
    """Generate a source file with at least 1 item, items separated by newlines."""
    # Generate 1-4 top-level items
    num_items = gen.rng.randint(1, 4)
    items: list[str] = []
    for _ in range(num_items):
        gen.current_depth += 1
        item = gen.generate("_item")
        gen.current_depth -= 1
        if item:
            items.append(item)

    if not items:
        # Fallback: generate a minimal program
        gen.current_depth += 1
        items.append(gen.generate("proc_definition"))
        gen.current_depth -= 1

    return "\n".join(items) + "\n"


def handle_import_declaration(gen: RailFuzzGenerator) -> str:
    """Generate an import declaration with proper spacing around ::."""
    parts = ["import"]

    # First module path segment
    parts.append(_fresh_ident(gen))

    # Optional additional path segments
    num_segments = gen.rng.randint(0, 2)
    for _ in range(num_segments):
        parts.append("::")
        parts.append(_fresh_ident(gen))

    # Optional final selector
    choice = gen.rng.random()
    if choice < 0.2:
        parts.append("::")
        parts.append("*")
    elif choice < 0.3:
        parts.append("::")
        parts.append("{")
        num_items = gen.rng.randint(1, 3)
        idents = [_fresh_ident(gen) for _ in range(num_items)]
        parts.append(", ".join(idents))
        parts.append("}")

    return " ".join(parts)


SEMANTIC_RULES: dict[str, callable] = {
    "source_file": handle_source_file,
    "import_declaration": handle_import_declaration,
    "identifier": handle_identifier,
    "_type": handle_type,
    "path_ident": handle_path_ident,
    "proc_definition": handle_proc_definition,
    "composite_definition": handle_composite_definition,
    "parameter_list": handle_parameter_list,
    "binding_declaration": handle_binding_declaration,
    "_block_let": handle_block_let,
    "postfix_expression": handle_postfix_expression,
    "state_entry": handle_state_entry,
    "actor_definition": handle_actor_definition,
    "expression": handle_expression,
    "atom": handle_atom,
}

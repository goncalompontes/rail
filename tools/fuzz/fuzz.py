"""Core Rail program generator with semantic awareness.

Reads tree-sitter's grammar.json and walks the CFG to generate
Rail source code, with semantic handlers for key rules.
"""

from __future__ import annotations

import json
import random
import re
import string
from typing import Any, Optional

from rail_rules import SEMANTIC_RULES, KEYWORDS
from semantic_context import SemanticContext


class RailFuzzGenerator:
    """Generates semantically aware Rail programs from a tree-sitter grammar.

    The generator reads grammar.json and walks the CFG nondeterministically,
    making random choices at CHOICE nodes. Semantic handlers override the
    generic walker for specific rules to produce semantically valid programs.

    Attributes:
        rules: Parsed grammar rules from grammar.json.
        semantic: SemanticContext tracking scopes, types, procs, etc.
        rng: Seeded random number generator for reproducibility.
        max_depth: Maximum AST depth to prevent infinite recursion.
        current_depth: Current recursion depth.
        max_repeat: Maximum repetitions for REPEAT/REPEAT1 nodes.
        validity: Probability (0-1) of making the semantically correct choice.
        _defining_name: Flag set when generating a definition-site identifier.
        _state_target: Flag set when generating a state transition target.
    """

    def __init__(self, grammar_path: str, seed: int = 0):
        with open(grammar_path) as f:
            grammar = json.load(f)
        self.rules: dict[str, Any] = grammar["rules"]
        self.semantic = SemanticContext()
        self.rng = random.Random(seed)
        self.max_depth = 15
        self.current_depth = 0
        self.max_repeat = 3
        self.validity = 0.85

        # Context flags for semantic handlers
        self._defining_name = False
        self._state_target = False
        self._last_expr_type: Any = None

        # Minimal set of predefined names for use-site references
        self._bootstrap_names: list[str] = [
            "x", "y", "z", "i", "j", "k", "n", "val", "item", "temp",
        ]

    def _random_identifier(self) -> str:
        """Generate a random valid Rail identifier."""
        length = self.rng.randint(1, 10)
        first = self.rng.choice(string.ascii_letters + "_")
        rest = "".join(self.rng.choices(string.ascii_letters + string.digits + "_", k=length - 1))
        return first + rest

    def _generate_from_pattern(self, pattern: str) -> str:
        """Generate a concrete string from a regex pattern.

        Handles common patterns found in the grammar:
        - [0-9]+ → random integer
        - "[^"]*" → random string literal
        - '[^'\\]' → random char literal
        - [a-zA-Z_][a-zA-Z0-9_]* → random identifier
        - \\s → single space
        - \\/\\/.* → random comment
        """
        # Whitespace
        if pattern == "\\s" or pattern == r"\s":
            return " "

        # Comment
        if pattern.startswith("\\/\\/") or pattern.startswith(r"\/\/"):
            comments = [" setup", " init", " check", " update", ""]
            return "//" + self.rng.choice(comments)

        # Integer literal
        if pattern == "[0-9]+":
            return str(self.rng.randint(0, 99999))

        # String literal
        if pattern.startswith('"') and pattern.endswith('"'):
            words = ["hello", "world", "test", "signal", "track", "main",
                     "line", "sensor", "gate", "stop", "go", "slow"]
            word = self.rng.choice(words)
            return f'"{word}"'

        # Char literal
        if pattern.startswith("'") and pattern.endswith("'"):
            chars = "abcxyzABXYZ!?@"
            return f"'{self.rng.choice(chars)}'"

        # Identifier
        if "a-zA-Z_" in pattern and "a-zA-Z0-9_" in pattern:
            for _ in range(50):
                name = self._random_identifier()
                if name not in KEYWORDS:
                    return name
            return f"v{self.rng.randint(100, 999)}"

        # Fallback: generate a random short string
        return self._random_identifier()

    def _fallback_token(self) -> str:
        """Generate a minimal valid token when max depth is exceeded."""
        choice = self.rng.randint(0, 4)
        if choice == 0:
            return str(self.rng.randint(0, 999))
        elif choice == 1:
            return self.rng.choice(["true", "false"])
        elif choice == 2:
            return "0"
        elif choice == 3:
            return f"'{self.rng.choice('abcxyz')}'"
        else:
            return '"test"'

    def generate(self, rule_name: str) -> str:
        """Generate a Rail program fragment from a grammar rule.

        Checks for semantic handlers first, then falls back to generic CFG walker.

        Args:
            rule_name: The name of the grammar rule to expand.

        Returns:
            Generated source code string.
        """
        if self.current_depth > self.max_depth:
            return self._fallback_token()

        self.current_depth += 1

        # Check for semantic handler
        if rule_name in SEMANTIC_RULES:
            result = SEMANTIC_RULES[rule_name](self)
            self.current_depth -= 1
            return result

        rule = self.rules.get(rule_name)
        if rule is None:
            # Undefined rule reference — generate placeholder
            self.current_depth -= 1
            return self._random_identifier()

        result = self._expand_rule(rule)

        self.current_depth -= 1
        return result

    def generate_with_context(self, rule_name: str, **context_flags: bool) -> str:
        """Generate with temporary context flags set.

        Args:
            rule_name: Grammar rule to expand.
            **context_flags: Context flags to set during generation.

        Returns:
            Generated source code string.
        """
        saved = {}
        for key, value in context_flags.items():
            attr = f"_{key}" if not key.startswith("_") else key
            saved[attr] = getattr(self, attr, None)
            setattr(self, attr, value)

        result = self.generate(rule_name)

        for attr, old_val in saved.items():
            setattr(self, attr, old_val)

        return result

    def _expand_rule(self, node: Any, field_name: str | None = None) -> str:
        """Expand a grammar node recursively.

        Handles all grammar node types: SEQ, CHOICE, REPEAT, REPEAT1,
        STRING, PATTERN, BLANK, SYMBOL, FIELD, PREC, PREC_LEFT.
        """
        node_type = node["type"]

        # FIELD — set context flags and expand content
        if node_type == "FIELD":
            name = node.get("name", "")
            content = node["content"]

            # Set context flags based on field name
            old_def = self._defining_name
            old_state = self._state_target

            if name == "name" and field_name != "target" and content.get("type") == "SYMBOL" and content.get("name") == "identifier":
                self._defining_name = True

            # For state transitions, target is a reference
            if name == "target":
                self._state_target = True

            result = self._expand_rule(content, name)

            self._defining_name = old_def
            self._state_target = old_state

            return result

        # Precedence wrappers
        if node_type == "PREC" or node_type == "PREC_LEFT":
            return self._expand_rule(node["content"])

        # SEQ — concatenate all members with spacing
        if node_type == "SEQ":
            parts = []
            for member in node["members"]:
                result = self._expand_rule(member)
                if result:
                    if (
                        parts
                        and parts[-1]
                        and not parts[-1][-1].isspace()
                        and not result[0].isspace()
                        # Don't add space before closing delimiters
                        and result[0] not in ")];,"
                        # Don't add space after opening delimiters that aren't word
                        # (but DO add space between words, numbers, ops)
                    ):
                        parts.append(" ")
                    elif (
                        parts
                        and parts[-1]
                        and parts[-1][-1] in "}]"
                        and result[0].isalnum()
                    ):
                        # Space between closing brace/bracket and next word
                        parts.append(" ")
                    parts.append(result)
            return "".join(parts)

        # CHOICE — pick one member at random
        if node_type == "CHOICE":
            member = self.rng.choice(node["members"])
            return self._expand_rule(member)

        # REPEAT — 0 to max_repeat times
        if node_type == "REPEAT":
            count = self.rng.randint(0, self.max_repeat)
            parts = []
            for _ in range(count):
                result = self._expand_rule(node["content"])
                if result:
                    parts.append(result)
            return "".join(parts)

        # REPEAT1 — 1 to max_repeat times
        if node_type == "REPEAT1":
            count = self.rng.randint(1, self.max_repeat)
            parts = []
            for _ in range(count):
                result = self._expand_rule(node["content"])
                if result:
                    parts.append(result)
            return "".join(parts)

        # STRING — literal token
        if node_type == "STRING":
            return node["value"]

        # PATTERN — generate from regex
        if node_type == "PATTERN":
            return self._generate_from_pattern(node["value"])

        # BLANK — empty
        if node_type == "BLANK":
            return ""

        # SYMBOL — reference to another rule
        if node_type == "SYMBOL":
            name = node["name"]
            return self.generate(name)

        # Fallback
        return ""

    def generate_program(self, rule_name: str = "source_file") -> str:
        """Generate a complete Rail program from the top-level rule.

        Resets all semantic state before generation. Retries if the
        generated program is empty (depth limit reached too early).

        Args:
            rule_name: Top-level grammar rule (default: source_file).

        Returns:
            Complete Rail source code string.
        """
        for attempt in range(5):
            self.current_depth = 0
            self._defining_name = False
            self._state_target = False
            self._last_expr_type = None
            self.semantic = SemanticContext()

            code = self.generate(rule_name).strip()
            if code:
                return code
            # Retry with different random state
            self.rng.random()

        return "proc main() { }"


def generate_program(grammar_path: str, seed: int = 0, max_depth: int = 15,
                     validity: float = 0.85) -> str:
    """Convenience function to generate a single Rail program.

    Args:
        grammar_path: Path to grammar.json.
        seed: Random seed for reproducibility.
        max_depth: Maximum AST depth.
        validity: Probability of semantically correct choices.

    Returns:
        Generated Rail source code string.
    """
    gen = RailFuzzGenerator(grammar_path, seed=seed)
    gen.max_depth = max_depth
    gen.validity = validity
    return gen.generate_program()

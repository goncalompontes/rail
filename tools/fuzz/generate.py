#!/usr/bin/env python3
"""Rail semantic-aware program generator.

Generates Rail source programs that are both syntactically and semantically
valid — correct scoping, valid type references, matching method calls,
correct state transitions, etc.

Uses tree-sitter's grammar.json for syntax structure but overlays a
Rail-specific semantic context to produce semantically valid programs.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

from fuzz import RailFuzzGenerator


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Generate semantically valid Rail programs.",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=(
            "Examples:\n"
            "  %(prog)s -n 5 --dry-run\n"
            "  %(prog)s -n 20 -o outputs/\n"
            "  %(prog)s -n 1 --seed 42 --max-depth 10\n"
            "  %(prog)s -n 100 --prefix test --validity 0.9\n"
        ),
    )

    parser.add_argument(
        "-n", "--count",
        type=int,
        default=10,
        metavar="N",
        help="Number of programs to generate (default: 10)",
    )
    parser.add_argument(
        "-o", "--output-dir",
        type=str,
        default="./outputs",
        metavar="DIR",
        help="Output directory (default: ./outputs)",
    )
    parser.add_argument(
        "--seed",
        type=int,
        default=0,
        metavar="SEED",
        help="Random seed for reproducibility (default: 0)",
    )
    parser.add_argument(
        "--max-depth",
        type=int,
        default=15,
        metavar="N",
        help="Maximum AST depth (default: 15)",
    )
    parser.add_argument(
        "--grammar",
        type=str,
        default=os.path.join(
            os.path.dirname(os.path.abspath(__file__)),
            "grammar.json",
        ),
        metavar="PATH",
        help="Path to grammar.json (default: ./grammar.json)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print programs to stdout instead of writing files",
    )
    parser.add_argument(
        "--prefix",
        type=str,
        default="program",
        metavar="STR",
        help="File name prefix (default: 'program')",
    )
    parser.add_argument(
        "--validity",
        type=float,
        default=0.85,
        metavar="FLOAT",
        help="Probability of semantically correct choice (0.0-1.0, default: 0.85)",
    )

    args = parser.parse_args()

    # Validate arguments
    if args.count < 1:
        print("error: count must be >= 1", file=sys.stderr)
        sys.exit(1)

    if not 0.0 <= args.validity <= 1.0:
        print("error: validity must be between 0.0 and 1.0", file=sys.stderr)
        sys.exit(1)

    grammar_path = Path(args.grammar)
    if not grammar_path.exists():
        print(
            f"error: grammar file not found: {grammar_path}",
            file=sys.stderr,
        )
        print(
            "  Copy or symlink grammar.json from rail-tree-sitter:",
            file=sys.stderr,
        )
        print(
            f"  cp /path/to/rail-tree-sitter/src/grammar.json {grammar_path}",
            file=sys.stderr,
        )
        sys.exit(1)

    # Set up output directory
    output_dir = Path(args.output_dir)
    if not args.dry_run:
        output_dir.mkdir(parents=True, exist_ok=True)

    # Track stats
    generated_count = 0
    error_count = 0

    for i in range(args.count):
        seed = args.seed + i  # Always unique per program

        gen = RailFuzzGenerator(str(grammar_path), seed=seed)
        gen.max_depth = args.max_depth
        gen.validity = args.validity

        try:
            code = gen.generate_program()
            full_code = code + "\n"

            if args.dry_run:
                if i > 0:
                    print()
                    print("─" * 60)
                    print()
                print(code)
            else:
                filename = f"{args.prefix}_{i:04d}.rail"
                filepath = output_dir / filename
                filepath.write_text(full_code)
                print(f"  wrote {filepath}")

            generated_count += 1

        except Exception as e:
            print(f"  error generating program {i}: {e}", file=sys.stderr)
            error_count += 1

    if args.dry_run:
        print(f"\n=== Generated {generated_count} program(s) ===")
    else:
        print(f"\n=== Generated {generated_count} program(s) to {output_dir}/ ===")

    if error_count:
        print(f"=== {error_count} error(s) ===", file=sys.stderr)


if __name__ == "__main__":
    main()

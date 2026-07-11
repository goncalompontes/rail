# Rail Fuzz — Semantic Program Generator

Generates semantically valid Rail programs for fuzz testing the compiler.

## Usage

```bash
# Generate 10 programs
python3 generate.py -n 10 -o outputs/

# Preview 3 programs
python3 generate.py -n 3 --dry-run
```

See `generate.py --help` for full options.

## How it works

Reads the tree-sitter grammar.json for syntax structure and overlays a Rail-specific
semantic context (symbol tables, type tracking, scopes) to produce programs that are
both syntactically and semantically valid.

## Requirements

- Python 3.10+

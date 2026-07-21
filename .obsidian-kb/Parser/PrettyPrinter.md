# Pretty Printer

**File:** `loco-core/src/parser/pretty/`

The pretty printer renders [[AST]] nodes back to Rail source text. Used for debugging and diagnostic output.

## Capabilities

| AST Node | Renders? | Known Issues |
|---|---|---|
| `Expr` | Yes | Tail expressions in blocks dropped |
| `Stmt` | Yes | Required semicolons may be omitted |
| `Block` | Yes | |
| `ProcDef` | Yes | |
| `CompositeDef` | Yes | |
| `BindingDecl` | Yes | |
| `Import` | Yes | |
| `Startup` | Yes | |
| `ActorDef` | Yes | (never fully tested — actors not analyzed) |
| `RouteDef` | Yes | |
| `AutomationDef` | Yes | |

## Known Bugs

From `share/docs/COMPILER_REVIEW.md`:

1. **Tail expressions dropped:** The pretty printer does not output the tail expression of blocks. A block like `{ 42; 43 }` is printed as `{ 42; }` instead of `{ 42; 43 }`.

2. **Required semicolons missing:** Expression statements may lack their terminating `;` in pretty-printed output.

3. **Synthetic nodes not handled:** Compiler-injected nodes (e.g., implicit loco) may produce garbled output.

## Usage

The pretty printer is used in:

- **Test assertions:** Debugging compilation output
- **Error messages:** Showing expected vs. actual source
- **CLI `--emit ast`:** (would need to be wired in CLI)

## Implementation

The pretty printer implements `Display` for each AST type by walking the tree recursively. It maintains indentation state and produces formatted Rail source.

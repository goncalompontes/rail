# String Interner

**File:** `loco-core/src/shared/interner.rs`

String interning is implemented via the `lasso` crate (v0.7.3, multi-threaded feature).

## Spur Type

```rust
pub type Spur = lasso::Spur;
```

An interned string handle — lightweight (8 bytes), copyable, `O(1)` comparison. Used pervasively throughout the compiler.

## Interner Wrapper

```rust
pub struct Interner {
    inner: lasso::ThreadedRodeo,
}
```

The wrapper ensures thread safety. `Spur` values can be resolved back to strings.

## Usage

Spur is used in:
- [[AST]]: `Ident.name: Spur`
- [[TypeSystem]]: `Field.0: Spur`, `DeviceDef.methods: SmolVec<(Spur, Id<ProcDef>)>`
- [[Semantic/ValueSystem]]: `Value::String(Spur)`
- [[ErrorModel]]: `SpurPath(Vec<Spur>)`

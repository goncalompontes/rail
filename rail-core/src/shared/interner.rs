//! Global string interner.
//!
//! Provides cheap, copyable string identifiers ([`Spur`]) via a
//! [`ThreadedRodeo`] under the hood. All interning and resolving is
//! transparent — the interner is a singleton initialized on first use.

use lasso::{Spur, ThreadedRodeo};
use std::sync::LazyLock;

/// Global interner instance, lazily initialized on first call.
static INTERNER: LazyLock<ThreadedRodeo<Spur>> = LazyLock::new(ThreadedRodeo::new);

/// Interns a string slice, returning a lightweight [`Spur`] key.
///
/// The returned key can be cheaply copied and compared. Use [`resolve`] to
/// recover the original string.
pub fn intern(s: impl AsRef<str>) -> Spur {
    INTERNER.get_or_intern(s)
}

/// Resolves an interned key back to the original string slice.
///
/// # Panics
/// Panics if `spur` was not produced by [`intern`] (should never happen in
/// correct usage of the compiler pipeline).
pub fn resolve(spur: Spur) -> &'static str {
    INTERNER.resolve(&spur)
}

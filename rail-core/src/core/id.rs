//! Type-safe identifier — a newtype index `Id<T>` with phantom type parameter.
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// Type-safe index into an [`IdVec`](super::id_vec::IdVec).
#[derive(Debug)]
pub struct Id<T> {
    index: usize,
    _phantom: PhantomData<fn() -> T>,
}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}
impl<T> Eq for Id<T> {}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> Id<T> {
    /// Returns the raw index backing this `Id`.
    #[must_use]
    pub fn index(self) -> usize {
        self.index
    }

    pub(crate) fn new(index: usize) -> Self {
        Id {
            index,
            _phantom: PhantomData,
        }
    }
}

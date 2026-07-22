//! Type-safe indexed map — `IdMap<K, V>` backed by `Vec<Option<V>>`.
use std::marker::PhantomData;

use super::id::Id;

/// A map indexed by `Id<K>`, storing values of type `V`.
/// Unlike `SparseVec<T>` (which has no key type), `IdMap` ensures
/// at the type level that you can only index with the correct `Id`.
pub struct IdMap<K, V> {
    slots: Vec<Option<V>>,
    _phantom: PhantomData<fn(K)>,
}

impl<K, V> IdMap<K, V> {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            _phantom: PhantomData,
        }
    }

    pub fn resize_for(&mut self, id: Id<K>) {
        let idx = id.index();
        if idx >= self.slots.len() {
            self.slots.resize_with(idx + 1, || None);
        }
    }

    pub fn get(&self, id: Id<K>) -> Option<&V> {
        self.slots.get(id.index())?.as_ref()
    }

    pub fn get_mut(&mut self, id: Id<K>) -> Option<&mut V> {
        self.slots.get_mut(id.index())?.as_mut()
    }

    pub fn insert(&mut self, id: Id<K>, value: V) {
        let idx = id.index();
        self.resize_for(id);
        self.slots[idx] = Some(value);
    }

    /// Removes and returns the value at `id`, if present.
    pub fn remove(&mut self, id: Id<K>) -> Option<V> {
        self.slots.get_mut(id.index())?.take()
    }

    pub fn iter(&self) -> impl Iterator<Item = &V> {
        self.slots.iter().filter_map(|s| s.as_ref())
    }

    /// Iterate over all keys (IDs) that have been inserted.
    pub fn keys(&self) -> impl Iterator<Item = Id<K>> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| slot.as_ref().map(|_| Id::new(i)))
    }

    /// The number of slots allocated (including empty ones).
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.slots.iter_mut().filter_map(|s| s.as_mut())
    }

    /// Iterate over all values mutably.
    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.iter_mut()
    }
}

impl<K, V> Default for IdMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

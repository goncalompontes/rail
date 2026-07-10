use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

/// Type-safe index into an [`IdVec`].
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

#[derive(Clone, Copy, Debug)]
struct Slot<T> {
    value: Option<T>,
    #[cfg(debug_assertions)]
    assigned: bool,
}

impl<T> Slot<T> {
    fn empty() -> Self {
        Slot {
            value: None,
            #[cfg(debug_assertions)]
            assigned: false,
        }
    }

    fn with(value: T) -> Self {
        Slot {
            value: Some(value),
            #[cfg(debug_assertions)]
            assigned: true,
        }
    }

    fn fill(&mut self, val: T) {
        self.value = Some(val);

        if cfg!(debug_assertions) {
            self.assigned = true;
        }
    }

    fn filled(&self) -> bool {
        if cfg!(debug_assertions) {
            self.assigned
        } else {
            self.value.is_some()
        }
    }

    fn as_ref(&self) -> Option<&T> {
        self.value.as_ref()
    }

    fn as_mut(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }
}

#[derive(Debug, Clone)]
pub struct IdVec<T> {
    slots: Vec<Slot<T>>,
}

impl<T> IdVec<T> {
    #[must_use]
    pub fn new() -> Self {
        IdVec { slots: Vec::new() }
    }

    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        IdVec {
            slots: Vec::with_capacity(cap),
        }
    }

    /// Reserve a slot and return an [`Id`] for it.
    pub fn allocate(&mut self) -> Id<T> {
        let index = self.slots.len();
        self.slots.push(Slot::empty());
        Id::new(index)
    }

    /// Fill a previously-allocated slot.
    ///
    /// Takes `Id` by value — all clones of the same `Id` share the
    /// same index, and the assignment check lives on the slot, so
    /// every clone correctly sees the slot as assigned.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if the slot was already assigned.
    pub fn assign(&mut self, id: &Id<T>, value: T) {
        #[cfg(debug_assertions)]
        assert!(
            !self.slots[id.index].filled(),
            "IdVec::assign: slot {} already assigned",
            id.index
        );
        self.slots[id.index].fill(value);
    }

    pub fn insert(&mut self, value: T) -> Id<T> {
        let index = self.slots.len();
        self.slots.push(Slot::with(value));

        Id::new(index)
    }

    pub fn get_mut_or_assign(&mut self, id: &Id<T>, f: impl FnOnce() -> T) -> &mut T {
        if !self.slots[id.index].filled() {
            self.assign(id, f());
        }
        self.get_mut(id)
    }

    /// Returns a reference to the value at `id`.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if `id` was never assigned.
    #[must_use]
    pub fn get(&self, id: &Id<T>) -> &T {
        #[cfg(debug_assertions)]
        assert!(
            self.slots[id.index].filled(),
            "IdVec::get: Id {{ index: {} }} was never assigned \
             (forgot `assign`?)",
            id.index
        );
        self.slots[id.index].as_ref().unwrap()
    }

    #[must_use]
    #[allow(clippy::missing_panics_doc)]
    pub fn get_mut(&mut self, id: &Id<T>) -> &mut T {
        debug_assert!(
            self.slots[id.index].filled(),
            "IdVec::get_mut: Id {{ index: {} }} was never assigned",
            id.index
        );
        self.slots[id.index].as_mut().unwrap()
    }

    /// Safe read — returns `None` if the slot is empty or out of bounds.
    /// Never panics.
    #[must_use]
    pub fn try_get(&self, id: &Id<T>) -> Option<&T> {
        self.slots.get(id.index)?.as_ref()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    #[allow(clippy::missing_panics_doc)]
    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        self.slots.iter().enumerate().filter_map(|(i, slot)| {
            if slot.filled() {
                Some((
                    Id {
                        index: i,
                        _phantom: PhantomData,
                    },
                    slot.as_ref().unwrap(),
                ))
            } else {
                None
            }
        })
    }

    #[allow(clippy::missing_panics_doc)]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Id<T>, &mut T)> {
        self.slots.iter_mut().enumerate().filter_map(|(i, slot)| {
            if slot.filled() {
                Some((
                    Id {
                        index: i,
                        _phantom: PhantomData,
                    },
                    slot.as_mut().unwrap(),
                ))
            } else {
                None
            }
        })
    }

    pub fn ids(&self) -> impl Iterator<Item = Id<T>> + use<'_, T> {
        self.slots.iter().enumerate().filter_map(|(i, slot)| {
            if slot.filled() {
                Some(Id {
                    index: i,
                    _phantom: PhantomData,
                })
            } else {
                None
            }
        })
    }
}

impl<T> Default for IdVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Index<Id<T>> for IdVec<T> {
    type Output = T;

    fn index(&self, id: Id<T>) -> &Self::Output {
        self.get(&id)
    }
}

impl<T> IndexMut<Id<T>> for IdVec<T> {
    fn index_mut(&mut self, id: Id<T>) -> &mut Self::Output {
        self.get_mut(&id)
    }
}

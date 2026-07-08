use std::collections::HashMap;

use lasso::Spur;

use crate::ast::Ident;

// A scope
pub struct Rib<T> {
    names: HashMap<Spur, (T, Ident)>,
}

impl<T> Rib<T> {
    fn new() -> Self {
        Self {
            names: HashMap::new(),
        }
    }

    fn insert(&mut self, ident: Ident, value: T) {
        self.names.insert(ident.name, (value, ident));
    }

    fn lookup(&self, name: Spur) -> Option<&(T, Ident)> {
        self.names.get(&name)
    }
}

// The stack of scopes
pub struct RibStack<T> {
    stack: Vec<Rib<T>>,
}

impl<T: Copy> Default for RibStack<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy> RibStack<T> {
    #[must_use]
    pub fn new() -> Self {
        RibStack { stack: Vec::new() }
    }

    /// Push a new scope frame.
    pub fn push_rib(&mut self) {
        self.stack.push(Rib::new());
    }

    /// Pop the current scope frame.
    ///
    /// # Panics
    ///
    /// Panics if the stack is empty.
    pub fn pop_rib(&mut self) {
        self.stack.pop().expect("RibStack: pop on empty stack");
    }

    /// Insert a binding into the current (innermost) rib.
    #[allow(clippy::missing_panics_doc)]
    pub fn insert(&mut self, ident: Ident, binding: T) {
        self.stack
            .last_mut()
            .expect("RibStack: no rib")
            .insert(ident, binding);
    }

    /// Look up a name, scanning from innermost to outermost.
    #[must_use]
    pub fn lookup(&self, name: Spur) -> Option<&(T, Ident)> {
        self.stack.iter().rev().find_map(|rib| rib.lookup(name))
    }

    /// Returns `true` if the stack is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }
}

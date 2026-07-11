//! Scope management — Rib and RibStack for lexical scope tracking.
use std::collections::HashMap;

use lasso::Spur;

use crate::parser::ast::Ident;

// A scope
pub struct Rib<T> {
    names: HashMap<Spur, (T, Option<Ident>)>,
}

impl<T> Rib<T> {
    fn new() -> Self {
        Self {
            names: HashMap::new(),
        }
    }

    fn insert(&mut self, ident: Ident, value: T) {
        self.names.insert(ident.name, (value, Some(ident)));
    }

    fn insert_synthetic(&mut self, name: Spur, value: T) {
        self.names.insert(name, (value, None));
    }

    fn lookup(&self, name: Spur) -> Option<&(T, Option<Ident>)> {
        self.names.get(&name)
    }
}

// A stack of Ribs.
pub struct RibStack<T> {
    stack: Vec<Rib<T>>,
}

impl<T> Default for RibStack<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> RibStack<T> {
    #[must_use]
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn push_rib(&mut self) {
        self.stack.push(Rib::new());
    }

    pub fn pop_rib(&mut self) {
        self.stack.pop();
    }

    pub fn insert(&mut self, ident: Ident, value: T) {
        if let Some(rib) = self.stack.last_mut() {
            rib.insert(ident, value);
        }
    }

    pub fn insert_synthetic(&mut self, name: Spur, value: T) {
        if let Some(rib) = self.stack.last_mut() {
            rib.insert_synthetic(name, value);
        }
    }

    pub fn lookup(&self, name: Spur) -> Option<&(T, Option<Ident>)> {
        for rib in self.stack.iter().rev() {
            if let Some(found) = rib.lookup(name) {
                return Some(found);
            }
        }
        None
    }
}

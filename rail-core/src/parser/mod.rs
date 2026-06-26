//! parser state: `ParseState` and `NodeId` generation.
//!
//! chumsky needs the parser state to implement [`Inspector`]. we use this
//! to thread two things through every parser combinator:
//!
//! * a bump arena (`Bump`) — all ast nodes are arena-allocated so we never
//!   need to think about ownership or drop order during parsing.
//! * a `NodeId` counter — every ast node gets a unique id at parse time.
//!   later passes (name resolution, type checking) use these ids to build
//!   side tables without mutating the ast.
//!
//! this follows rustc's pattern of assigning `NodeId`s during parsing so
//! that every subsequent pass can refer to nodes by stable identity.

use bumpalo::Bump;
use chumsky::{
    error::Rich,
    extra::{self},
    input::{Cursor, Input},
    inspector::Inspector,
};
use std::cell::Cell;

use crate::lexer::Token;

/// the chumsky error type for rail programs.
pub type Error<'tok, 'src> = Rich<'tok, Token<'src>>;

/// the chumsky extra state type — swap out [`ParseState`] for our own
/// [`ParseState`] so combinators can call `state.arena` and `state.next_id()`.
pub type Extra<'tok, 'src, 'bump> = extra::Full<Error<'tok, 'src>, ParseState<'bump>, ()>;

pub type MapExtra<'a, 'b, I, E> = chumsky::input::MapExtra<'a, 'b, I, E>;

/// shorthand for a boxed chumsky parser that uses our [`Extra`] state.
pub type BoxedParser<'tok, 'src, 'bump, I, O> =
    chumsky::Boxed<'tok, 'tok, I, O, Extra<'tok, 'src, 'bump>>;

// sub-modules, one per grammar production:
pub(super) mod util;

pub mod expr;
pub mod stmt;

pub mod actor;
pub mod binding;
pub mod composite;
pub mod import;
pub mod proc;
pub mod program;
pub mod startup;
pub mod types;

/// a stable unique id for a single ast node.
///
/// `NodeId`s are assigned monotonically during parsing and never reused.
/// they are `Copy` so they can be freely stored in side tables (the
/// resolution map, type annotations, etc.) without borrowing the ast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub u32);

/// monotonically increasing id generator.
///
/// uses [`Cell<u32>`] because parsing is single-threaded and `Cell` is
/// both `Clone` (needed by chumsky's `Inspector::Checkpoint`) and cheaper
/// than an `AtomicU32`.
#[derive(Clone)]
pub struct NodeIdGen {
    next: Cell<u32>,
}

impl Default for NodeIdGen {
    fn default() -> Self {
        Self::new()
    }
}

impl NodeIdGen {
    #[must_use]
    pub fn new() -> Self {
        NodeIdGen { next: Cell::new(0) }
    }

    /// returns the next `NodeId` and advances the counter.
    pub fn next(&self) -> NodeId {
        let id = self.next.get();
        self.next.set(id + 1);
        NodeId(id)
    }
}

/// chumsky parser state that bundles the bump arena + id generator.
///
/// parser combinators access it through `e.state()` (the `MapExtra` argument).
/// because it implements [`Inspector`] with a unit `Checkpoint`, chumsky knows
/// how to save/rewind state during backtracking — we just don't actually need
/// to do anything special on rewind since id generation is monotonic anyway.
pub struct ParseState<'bump> {
    pub arena: &'bump Bump,
    id_gen: NodeIdGen,
}

impl<'bump> ParseState<'bump> {
    pub fn new(arena: &'bump Bump) -> Self {
        ParseState {
            arena,
            id_gen: NodeIdGen::new(),
        }
    }

    /// convenience: allocate a fresh `NodeId` from the wrapped generator.
    pub fn next_id(&self) -> NodeId {
        self.id_gen.next()
    }
}

// needed because chumsky sometimes clones the state when backtracking.
// the clone shares the same arena and gets its own fresh id generator
// (the ids will diverge, but only one clone "wins" after backtracking).
impl Clone for ParseState<'_> {
    fn clone(&self) -> Self {
        ParseState {
            arena: self.arena,
            id_gen: self.id_gen.clone(),
        }
    }
}

impl<'src, I: Input<'src>> Inspector<'src, I> for ParseState<'_> {
    type Checkpoint = ();

    #[inline(always)]
    fn on_token(&mut self, _: &<I as Input<'src>>::Token) {}

    #[inline(always)]
    fn on_save<'parse>(&self, _: &Cursor<'src, 'parse, I>) -> Self::Checkpoint {}

    #[inline(always)]
    fn on_rewind<'parse>(
        &mut self,
        _: &chumsky::input::Checkpoint<'src, 'parse, I, Self::Checkpoint>,
    ) {
    }
}

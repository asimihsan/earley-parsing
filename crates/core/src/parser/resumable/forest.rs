//! Dense, non-recursive packed-forest state graph.
//!
//! The recognizer records one immutable state node for each Earley item.  A
//! packed edge points to the predecessor item and records the symbol consumed
//! by that transition.  Keeping this graph separate from token-kind values is
//! important: resumable parsing is driven by dense numeric IDs and never
//! formats or hashes the generic token brand.

#![allow(clippy::redundant_pub_crate)]

use super::lattice::TerminalId;
use super::preparation_input::TerminalRole;
use crate::TokenKind;
use std::sync::Arc;

/// Dense grammar symbol used by the resumable recognizer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DenseSymbol {
    /// A nonterminal index.
    Nonterminal(u32),
    /// A prepared terminal identity.
    Terminal(TerminalId),
}

/// One dense grammar production.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DenseProduction {
    /// Left-hand-side nonterminal index.
    pub(crate) lhs: u32,
    /// Right-hand-side symbols in source order.
    pub(crate) rhs: Vec<DenseSymbol>,
}

/// Numeric grammar view consumed by the resumable runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DenseGrammar {
    /// Start nonterminal index.
    pub(crate) start: u32,
    /// Productions in stable dense order.
    pub(crate) productions: Vec<DenseProduction>,
    /// Production IDs grouped by left-hand side.
    pub(crate) productions_by_lhs: Vec<Vec<usize>>,
    /// Admission role for each dense terminal.
    pub(crate) terminal_roles: Arc<[TerminalRole]>,
}

/// Dense identifier for one chart state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StateId(pub(crate) u32);

/// A terminal or completed child consumed by one packed edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ForestAtom {
    /// An index into the immutable canonical lattice retained by recognition.
    Terminal(usize),
    /// A completed child chart state.
    Child(StateId),
    /// An index into the immutable compressed completion arena.
    Leo(usize),
}

/// One packed derivation edge in the state graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ForestBacklink {
    /// Earlier chart state, or `None` for a seed state.
    pub(crate) predecessor: Option<StateId>,
    /// Symbol consumed after the predecessor.
    pub(crate) atom: Option<ForestAtom>,
}

/// One globally linked packed edge in stable insertion order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ForestBacklinkEntry {
    /// Packed edge payload.
    pub(crate) backlink: ForestBacklink,
    /// Next edge for the owning chart state.
    pub(crate) next: Option<usize>,
}

/// One chart state and its structurally deduplicated packed edges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ForestState {
    /// Production ID.
    pub(crate) production: usize,
    /// Dot position in that production.
    pub(crate) dot: usize,
    /// Origin source position.
    pub(crate) origin: usize,
    /// End source position.
    pub(crate) end: usize,
    pub(crate) pass: super::recognition_types::RecognitionPass,
    /// First packed edge in the global backlink arena.
    pub(crate) backlink_head: Option<usize>,
    /// Last packed edge in the global backlink arena.
    pub(crate) backlink_tail: Option<usize>,
    /// Number of packed edges for this state.
    pub(crate) backlink_len: usize,
}

/// Dense index of a link in the shared Leo arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct LeoLinkId(pub(crate) u32);

/// A suppressed completed production represented by its original waiter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeoLink {
    pub(crate) waiter: StateId,
    pub(crate) higher: Option<LeoLinkId>,
}

/// A child completion and the lowest link in its shared trail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeoCompletion {
    pub(crate) child: StateId,
    pub(crate) first_link: LeoLinkId,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LeoForest {
    pub(crate) links: Vec<LeoLink>,
    pub(crate) completions: Vec<LeoCompletion>,
}

/// Recognition handoff consumed by the traversal session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ForestInput<K: TokenKind> {
    /// Dense grammar used to interpret state production IDs.
    pub(crate) grammar: Arc<DenseGrammar>,
    /// All chart states in allocation order.
    pub(crate) states: Vec<ForestState>,
    /// Globally linked packed edges in stable insertion order.
    pub(crate) backlinks: Vec<ForestBacklinkEntry>,
    pub(crate) leo: LeoForest,
    /// Completed start states in stable chart order.
    pub(crate) roots: Vec<StateId>,
    /// Whether any root was accepted.
    pub(crate) accepted: bool,
    /// Generic brand marker; no value is stored or inspected.
    pub(crate) _brand: std::marker::PhantomData<K>,
}

impl<K: TokenKind> ForestInput<K> {
    pub(crate) const fn new(
        grammar: Arc<DenseGrammar>,
        states: Vec<ForestState>,
        backlinks: Vec<ForestBacklinkEntry>,
        roots: Vec<StateId>,
        accepted: bool,
    ) -> Self {
        Self {
            grammar,
            states,
            backlinks,
            leo: LeoForest {
                links: Vec::new(),
                completions: Vec::new(),
            },
            roots,
            accepted,
            _brand: std::marker::PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ForestAtom;
    use std::mem::size_of;

    #[test]
    fn packed_atoms_fit_in_two_machine_words() {
        assert!(size_of::<ForestAtom>() <= 2 * size_of::<usize>());
    }
}

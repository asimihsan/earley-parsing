// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! **Shared Packed Parse Forest (SPPF)** implementation.
//!
//! While the `Chart` captures *control* information, the SPPF stores
//! *data*: every substring `[i, j)` that derives a grammar symbol along with
//! *all* (packed) derivations for that span.
//!
//! Node types:
//! * **Symbol node**  – labelled by `(symbol, i, j)` and owns a list of packed
//!   derivations.
//! * **Packed node**  – one concrete production + child list that derives the
//!   parent span.  Multiple packed nodes under the same symbol node encode
//!   ambiguity without duplicating shared sub-spans.
//!
//! Relationships:
//! * Built in lock-step with the Earley driver.  Every *scan* creates a terminal
//!   leaf; every *complete* creates or re-uses a symbol node and attaches a new
//!   packed alternative.

// Submodules
pub mod count;
pub mod debug;
pub mod node;
pub mod packed_visualization;
pub mod traversal;
pub mod visualization;

// Re-exports
pub use count::ParseCount;
pub use node::{IntermediateNode, Node, Packed, PackedProd, SlotKey, SppfId, SymbolNode};
pub use traversal::{ParseTree, Traversal};
pub use visualization::TreeNode;

use crate::Span;
use crate::TokenKind;
use crate::grammar::Symbol;
use crate::hasher::HashMap;
use serde::{Deserialize, Serialize};

/// Shared-Packed Parse Forest – cubic representation of *all* parses.
#[derive(Clone, Serialize, Deserialize)]
pub struct Sppf<T: TokenKind> {
    /// Bump-allocated nodes.
    pub(crate) arena: Vec<Node<T>>,

    /// `(sym,j,i)` → id lookup table for O(1) dedup of *symbol* nodes.
    pub(crate) sym_memo: HashMap<(Symbol<T>, Span), SppfId>,

    /// `(slot,j,i)` → id lookup table for O(1) dedup of *intermediate* nodes.
    pub(crate) slot_memo: HashMap<(SlotKey, Span), SppfId>,
}

impl<T: TokenKind> Default for Sppf<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: TokenKind> Sppf<T> {
    /// Create an **empty** forest.
    #[must_use]
    pub fn new() -> Self {
        Self {
            arena: Vec::new(),
            sym_memo: HashMap::default(),
            slot_memo: HashMap::default(),
        }
    }

    // ---------------------------------------------------------------------
    // Node builders (MAKE_NODE helpers)
    // ---------------------------------------------------------------------

    /// Return the unique **symbol** node `(sym,i,j)`.
    #[inline]
    #[must_use]
    pub fn symbol(&mut self, sym: Symbol<T>, span: impl Into<Span>) -> SppfId {
        let span = span.into();
        debug_assert!(
            span.start() <= span.end(),
            "SPPF invariant violated: i > j ({span})"
        );
        if let Some(&id) = self.sym_memo.get(&(sym.clone(), span)) {
            return id;
        }
        let id = SppfId(self.arena.len());
        self.sym_memo.insert((sym.clone(), span), id);
        self.arena.push(Node::Symbol(SymbolNode {
            sym,
            span,
            family: Vec::new(),
        }));
        id
    }

    /// Return the unique **intermediate** node `(slot,i,j)`.
    #[inline]
    #[must_use]
    pub fn intermediate(&mut self, slot: SlotKey, span: impl Into<Span>) -> SppfId {
        let span = span.into();
        if let Some(&id) = self.slot_memo.get(&(slot, span)) {
            return id;
        }
        let id = SppfId(self.arena.len());
        self.slot_memo.insert((slot, span), id);
        self.arena.push(Node::Intermediate(IntermediateNode {
            slot,
            span,
            family: Vec::new(),
        }));
        id
    }

    // ---------------------------------------------------------------------
    // Packed derivations
    // ---------------------------------------------------------------------

    /// Attach one packed derivation `(prod,left,right,pivot)` under `parent`.
    /// Returns `true` **iff** the derivation was new (deduplicated).
    #[inline]
    pub fn add_family(
        &mut self,
        parent: SppfId,
        prod: PackedProd,
        pivot: usize,
        left: SppfId,
        right: SppfId,
    ) -> bool {
        let family = match &mut self.arena[parent.0] {
            Node::Symbol(node) => &mut node.family,
            Node::Intermediate(node) => &mut node.family,
        };

        // Dedup by structural equality.
        if family
            .iter()
            .any(|p| p.prod == prod && p.pivot == pivot && p.left == left && p.right == right)
        {
            return false;
        }
        family.push(Packed {
            prod,
            pivot,
            left,
            right,
        });
        true
    }

    // ---------------------------------------------------------------------
    // Accessors
    // ---------------------------------------------------------------------

    /// Immutable view of a node by id.
    #[inline]
    #[must_use]
    pub fn get(&self, id: SppfId) -> &Node<T> {
        &self.arena[id.0]
    }

    /// Number of nodes stored.
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.arena.len()
    }

    /// Total number of packed edges across all nodes.
    #[must_use]
    pub fn edge_count(&self) -> usize {
        self.arena
            .iter()
            .map(|node| match node {
                Node::Symbol(sym) => sym.family.len(),
                Node::Intermediate(inter) => inter.family.len(),
            })
            .sum()
    }

    /// Is the forest empty?
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Return the unique root node `(start,0,n)` if it exists.  Requires that
    /// the forest was populated while parsing *n* tokens.
    #[must_use]
    pub fn root(&self, start: Symbol<T>, n: usize) -> Option<SppfId> {
        self.root_span(start, Span::new(0, n))
    }

    /// Return the unique root node for an explicit span `(start, span.start, span.end)`.
    ///
    /// This is primarily useful for text-mode local lexing, where parsing can
    /// start at a non-zero canonical position (e.g., after skipping leading trivia).
    #[must_use]
    pub fn root_span(&self, start: Symbol<T>, span: Span) -> Option<SppfId> {
        self.sym_memo.get(&(start, span)).copied()
    }
}

// -----------------------------------------------------------------------------
// Tests (unit + property based)
// -----------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Symbol;
    use crate::test_util::Tok;

    fn term(t: Tok) -> Symbol<Tok> {
        Symbol::T(t)
    }

    #[test]
    fn symbol_node_is_unique() {
        let mut sppf = Sppf::<Tok>::new();
        let id1 = sppf.symbol(term(Tok::A), Span::new(0, 1));
        let id2 = sppf.symbol(term(Tok::A), Span::new(0, 1));
        assert_eq!(id1, id2);
        assert_eq!(sppf.len(), 1);
    }

    #[test]
    fn add_family_deduplicates() {
        let mut sppf = Sppf::<Tok>::new();
        let parent = sppf.symbol(term(Tok::A), Span::new(0, 2));
        let left = sppf.symbol(term(Tok::B), Span::new(0, 1));
        let right = sppf.symbol(term(Tok::B), Span::new(1, 2));
        assert!(sppf.add_family(parent, PackedProd::Normal(0), 1, left, right)); // first time
        assert!(!sppf.add_family(parent, PackedProd::Normal(0), 1, left, right)); // duplicate
    }
}

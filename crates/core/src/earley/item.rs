// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use serde::{Deserialize, Serialize};

/// Phase of an Earley item – determines how it should be processed next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Phase {
    /// Dot is at the end – item is complete and can trigger completion.
    Complete,
    /// Dot is before a terminal – item can be advanced by scanning.
    Scan,
    /// Dot is before a non-terminal – item can trigger prediction.
    Predict,
}

/// A human-readable representation of an Earley item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrettyItem {
    /// Human-readable text representation of the dotted production.
    pub text: String,
    /// Phase classification for styling/processing.
    pub phase: Phase,
}

/// Earley **item** – a dotted production with an origin position.
///
/// This compact value type (three `usize`s) is what the parser stores in each
/// `Chart` column.  Equality & hashing ignore any graph pointers; parse control
/// and forest construction live elsewhere.
///
/// Invariants:
/// * `dot <= rhs.len()` for the referenced production.
/// * `origin` <= current input position when the item is active.
///
/// Earley item ⟨prod, dot, origin⟩
/// - `prod`: index into `Grammar::productions`
/// - `dot`:  position within that production's RHS (`0..=rhs.len()`)
/// - `origin`: input position where this item started (Earley set index)
/// - `sppf_id`: optional pointer into the [`SPPF`](crate::earley::sppf) that
///   represents the sub-span recognised so far by *this* item.  `None` means
///   “no parse data yet” – typical for freshly predicted items.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Item {
    /// Index into `Grammar::productions` identifying the production rule.
    pub prod: usize,

    /// Dot position inside the production's RHS (`0..=rhs.len()`).
    pub dot: usize,

    /// Input position where this item was first predicted/scanned (column
    /// index).  Always <= current input offset.
    pub origin: usize,

    /// Optional pointer to the SPPF node that represents the substring parsed
    /// so far by this item.  This is `None` for predicted items and becomes
    /// `Some(id)` after a **scan** or **complete** action has created or re-used
    /// the corresponding SPPF node.
    pub sppf_id: Option<crate::earley::sppf::SppfId>,
}

impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        self.prod == other.prod && self.dot == other.dot && self.origin == other.origin
    }
}

impl Eq for Item {}

impl std::hash::Hash for Item {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.prod.hash(state);
        self.dot.hash(state);
        self.origin.hash(state);
    }
}

impl Item {
    /// Create a *seed* item `A → ·α` that starts in column `origin`.
    ///
    /// This is the form inserted by the **predictor** when it lifts a
    /// production into the current chart column.  The dot begins at position
    /// `0` and `sppf_id` is `None` because no input has been matched yet.
    ///
    /// # Parameters
    /// * `prod`   – index of the production to seed.
    /// * `origin` – Earley column in which the production is predicted.
    #[inline]
    #[must_use]
    pub const fn seed(prod: usize, origin: usize) -> Self {
        Self {
            prod,
            dot: 0,
            origin,
            sppf_id: None,
        }
    }

    /// Return a **new** [`Item`] that advances the dot by **one** symbol.
    ///
    /// * If `new_child` is `Some(id)` the returned item’s `sppf_id` becomes
    ///   that `id` (typical for scan/complete when a new subtree is
    ///   recognised).
    /// * If `new_child` is `None` the existing `self.sppf_id` is preserved –
    ///   this is crucial when repeatedly advancing through a long production
    ///   via intermediate nodes: the pointer to the *prefix* parsed so far
    ///   must survive until a packed derivation is attached.
    ///
    /// This helper is used by both the *scan* and *complete* steps to move an
    /// existing item forward in the production while recording the parse
    /// subtree recognised for the symbol just consumed.
    ///
    /// # Panics (debug-only)
    /// Panics if `self.dot == usize::MAX`.  In practice the dot will always
    /// be less than or equal to the RHS length; this check simply guards
    /// against overflow.
    #[inline]
    #[must_use]
    pub fn advance(&self, new_child: Option<crate::earley::sppf::SppfId>) -> Self {
        debug_assert!(self.dot != usize::MAX, "dot overflow on advance()");

        // Preserve existing pointer when the caller provides no new child.
        let combined_id = new_child.or(self.sppf_id);

        Self {
            prod: self.prod,
            dot: self.dot + 1,
            origin: self.origin,
            sppf_id: combined_id,
        }
    }

    /// Return the symbol immediately to the right of the dot, if any.
    #[inline]
    #[must_use]
    pub fn next_symbol<'g, Tok>(
        &self,
        grammar: &'g crate::grammar::Grammar<Tok>,
    ) -> Option<&'g crate::grammar::Symbol<Tok>> {
        let prod = &grammar.productions[self.prod];
        prod.rhs.get(self.dot)
    }

    /// Convert this item to a human-readable representation.
    ///
    /// Shows the dotted production in the form `LHS → α • β (origin)`
    /// where the dot separates what has been recognized from what remains.
    ///
    /// # Example
    /// ```rust,ignore
    /// # use earley_parsing_core::earley::item::{Item, Phase};
    /// # use earley_parsing_core::grammar::{Grammar, Production, Symbol};
    /// # use earley_parsing_core::test_util::{Tok, nt};
    /// let prods = vec![
    ///     Production::new(nt(0), [Symbol::T(Tok::A), Symbol::T(Tok::B)]),
    /// ];
    /// let grammar = Grammar::new(nt(0), prods);
    /// let item = Item { prod: 0, dot: 1, origin: 0, sppf_id: None };
    /// let pretty = item.pretty(&grammar);
    /// assert_eq!(pretty.text, "S0 → a • b (0)");
    /// assert_eq!(pretty.phase, Phase::Scan);
    /// ```
    #[must_use]
    pub fn pretty<T>(&self, grammar: &crate::grammar::Grammar<T>) -> PrettyItem
    where
        T: crate::TokenKind,
    {
        let prod = &grammar.productions[self.prod];
        let lhs_name = grammar.pretty_nt(prod.lhs);

        // Build the RHS with dot insertion
        let mut rhs_parts = Vec::new();

        // Add symbols before the dot
        for (i, sym) in prod.rhs.iter().enumerate() {
            if i == self.dot {
                rhs_parts.push("•".to_string());
            }
            rhs_parts.push(grammar.pretty_sym(sym));
        }

        // If dot is at the end, add it after all symbols
        if self.dot == prod.rhs.len() {
            rhs_parts.push("•".to_string());
        }

        // Handle empty production case
        let rhs_text = if rhs_parts.is_empty() || (rhs_parts.len() == 1 && rhs_parts[0] == "•") {
            "• ε".to_string()
        } else {
            rhs_parts.join(" ")
        };

        let text = format!("{} → {} ({})", lhs_name, rhs_text, self.origin);

        // Determine phase
        let phase = if self.dot == prod.rhs.len() {
            Phase::Complete
        } else {
            match &prod.rhs[self.dot] {
                crate::grammar::Symbol::T(_) => Phase::Scan,
                crate::grammar::Symbol::N(_) => Phase::Predict,
            }
        };

        PrettyItem { text, phase }
    }
}

// -------------------------------------------------------------------------
// Unit tests for `Item` helpers.
// -------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::{Grammar, Production, Symbol};
    use crate::test_util::Tok;

    fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    // Helper to create compact Item instances for tests.
    fn item(prod: usize, dot: usize, origin: usize) -> Item {
        Item {
            prod,
            dot,
            origin,
            sppf_id: None,
        }
    }

    #[test]
    fn seed_constructor_sets_defaults() {
        let item = Item::seed(42, 3);
        assert_eq!(item.prod, 42);
        assert_eq!(item.dot, 0);
        assert_eq!(item.origin, 3);
        assert_eq!(item.sppf_id, None);
    }

    #[test]
    fn advance_increments_dot_and_preserves_other_fields() {
        let original = item(5, 2, 1);
        let advanced = original.advance(None);

        assert_eq!(advanced.prod, 5);
        assert_eq!(advanced.dot, 3);
        assert_eq!(advanced.origin, 1);
        assert_eq!(advanced.sppf_id, None);
    }

    #[test]
    fn next_symbol_returns_correct_rhs_member() {
        let prods = vec![Production::new(
            nt(0),
            [Symbol::T(Tok::A), Symbol::T(Tok::B)],
        )];
        let g = Grammar::new(nt(0), prods);
        let item = item(0, 1, 0);

        let next = item.next_symbol(&g);
        assert_eq!(next, Some(&Symbol::T(Tok::B)));
    }

    #[test]
    fn pretty_item_dot_at_beginning() {
        let prods = vec![Production::new(
            nt(0),
            [Symbol::T(Tok::A), Symbol::T(Tok::B)],
        )];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.text, "S0 → • a b (0)");
        assert_eq!(pretty.phase, Phase::Scan);
    }

    #[test]
    fn pretty_item_dot_in_middle() {
        let prods = vec![Production::new(
            nt(0),
            [Symbol::T(Tok::A), Symbol::N(nt(1))],
        )];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 1,
            origin: 2,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.text, "S0 → a • S1 (2)");
        assert_eq!(pretty.phase, Phase::Predict);
    }

    #[test]
    fn pretty_item_dot_at_end() {
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 1,
            origin: 1,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.text, "S0 → a • (1)");
        assert_eq!(pretty.phase, Phase::Complete);
    }

    #[test]
    fn pretty_item_empty_production() {
        let prods = vec![Production::<Tok>::new(nt(0), [])];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.text, "S0 → • ε (0)");
        assert_eq!(pretty.phase, Phase::Complete);
    }

    #[test]
    fn pretty_item_with_custom_names() {
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(1)), Symbol::T(Tok::A)]),
            Production::new(nt(1), [Symbol::T(Tok::B)]),
        ];
        let names = vec!["Expr", "Term"];
        let grammar = Grammar::with_names(nt(0), prods, names);
        let item = Item {
            prod: 0,
            dot: 1,
            origin: 0,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.text, "Expr → Term • a (0)");
        assert_eq!(pretty.phase, Phase::Scan);
    }

    #[test]
    fn phase_classification_scan() {
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.phase, Phase::Scan);
    }

    #[test]
    fn phase_classification_predict() {
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(1))]),
            Production::new(nt(1), [Symbol::T(Tok::A)]),
        ];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.phase, Phase::Predict);
    }

    #[test]
    fn phase_classification_complete() {
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let grammar = Grammar::new(nt(0), prods);
        let item = Item {
            prod: 0,
            dot: 1,
            origin: 0,
            sppf_id: None,
        };

        let pretty = item.pretty(&grammar);
        assert_eq!(pretty.phase, Phase::Complete);
    }
}

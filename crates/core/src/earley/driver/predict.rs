// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Predict step implementation.
//!
//! When the dot of an item `(A → α • B β, i)` is in front of a non-terminal `B`,
//! **predict** adds one new item to the *current* column `k` for every
//! production of `B`.  The new items are of the form `(B → · γ, k)`, i.e. they
//! start at the current position.
//!
//! This implementation is classical Earley – no look-ahead is performed.
//!
//! Book-keeping done here when the `events` feature is enabled:
//! • `ChartInsert` for each new predicted item.

use super::Earley;
use crate::Span;
use crate::TokenKind;
use crate::earley::item::Item;
#[cfg(feature = "events")]
use crate::event::Change;
#[cfg(feature = "events")]
use crate::event::Trigger;
use crate::event::{Changes, Event, StepKind};
use crate::grammar::Symbol;
use crate::new_triggers;
use crate::push_change;
use tracing::trace;

impl<Tok> Earley<'_, Tok>
where
    Tok: TokenKind,
{
    /// Attempt a **predict** step for `item` in column `k`.
    ///
    /// If the item's dot is before a non-terminal, this will add all of that
    /// non-terminal's productions to the chart at column `k`, originating at `k`.
    ///
    /// Returns an [`Event`] with `StepKind::Predict` if it made any changes to
    /// the chart.
    #[allow(dead_code)]
    pub(crate) fn predict(&mut self, k: usize, item: Item) -> Option<Event<Tok>> {
        trace!(column = k, ?item, "predict: start");

        // 1. Unpack the item's next symbol – must be a non-terminal.
        let nt = if let Some(Symbol::N(nt)) = item.next_symbol(self.grammar.as_ref()) {
            *nt
        } else {
            return None; // not a non-terminal, so predict is a no-op
        };

        // 2. Collect changes for the event.
        let mut changes = Changes::<Tok>::default();

        // Create triggers vector (feature-gated)
        let triggers = new_triggers!(Trigger {
            col: k,
            item,
            note: None,
        });

        let mut something_changed = false;

        // 3. For each production of that non-terminal, create a new item.
        let prod_ids = self
            .grammar
            .prod_ids_of(nt)
            .map_or_default(<[usize]>::to_vec);
        for prod_id in prod_ids {
            let new_item = Item::seed(prod_id, k);
            if self.insert_item(k, new_item) {
                self.note_predicted();
                trace!(?new_item, "predict: inserted item");
                push_change!(
                    changes,
                    Change::ChartInsert {
                        col: k,
                        item: new_item
                    }
                );
                something_changed = true;
            }
        }

        // 4. Nullable-skip (Aycock–Horspool): if this non-terminal already
        // completed in the current column, advance immediately.
        if self.completed_nullables.contains(&nt) {
            let parent_sppf_id_opt = if self.use_sppf {
                let right_id = self.sppf.symbol(Symbol::N(nt), Span::new(k, k));
                Some(self.build_parent_with_packed(item, k, k, right_id, &mut changes))
            } else {
                None
            };

            let advanced = item.advance(parent_sppf_id_opt);
            if self.insert_item(k, advanced) {
                self.note_predicted();
                trace!(?advanced, "predict: nullable-skip inserted item");
                push_change!(
                    changes,
                    Change::ChartInsert {
                        col: k,
                        item: advanced
                    }
                );
                something_changed = true;
            }
        }

        // 5. Return an event only if we actually changed the chart.
        if something_changed {
            Some(Event {
                kind: StepKind::Predict,
                changes,
                triggers,
            })
        } else {
            None
        }
    }
}

#[cfg(all(test, feature = "events"))]
mod tests {
    use super::*;
    use crate::event::Change;
    use crate::grammar::{Grammar, Production, Symbol};
    use crate::test_util::{Tok, arb_small_grammar, init_tracing};
    use proptest::prelude::*;
    use std::sync::Arc;

    const fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    #[test]
    fn predict_inserts_new_item() {
        init_tracing();
        // Grammar: S → A ; A → 'a'
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(1))]),
            Production::new(nt(1), [Symbol::T(Tok::A)]),
        ];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A];
        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        // Predict S → · A
        let waiter = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        let ev = p.predict(0, waiter).expect("predict returned None");
        assert_eq!(ev.kind, StepKind::Predict);

        // Should insert A → · 'a' into chart[0]
        let new_item_opt = ev.changes.into_iter().find_map(|chg| match chg {
            Change::ChartInsert { item, col } => (col == 0).then_some(item),
            _ => None,
        });
        let new_item = new_item_opt.expect("missing ChartInsert for new item");
        assert_eq!(new_item.prod, 1); // A → 'a'
        assert_eq!(new_item.dot, 0);
        assert_eq!(new_item.origin, 0);
    }

    // Property: predict should be a no-op when the next symbol is not a
    // non-terminal or the dot is at the end.
    proptest! {
        #[test]
        fn predict_noop_when_not_applicable(
            g in arb_small_grammar(),
            tokens in prop::collection::vec(prop::sample::select(vec![Tok::A, Tok::B]), 0..=3)
        ) {
            init_tracing();
            let grammar = Arc::new(Grammar::new(nt(0), g));
            let mut p = Earley::builder()
                .grammar(grammar)
                .tokens(&tokens)
                .build();

            // Iterate over all possible items in the grammar
            for prod_id in 0..p.grammar.productions.len() {
                let prod = &p.grammar.productions[prod_id];
                for dot in 0..=prod.rhs.len() {
                    let item = Item { prod: prod_id, dot, origin: 0, sppf_id: None };
                    let next_sym = item.next_symbol(p.grammar.as_ref());

                    if !matches!(next_sym, Some(Symbol::N(_))) {
                        prop_assert!(p.predict(0, item).is_none(), "predict should be no-op");
                    }
                }
            }
        }

        // Property: predict should never add duplicate items to the chart.
        #[test]
        fn predict_never_duplicates(
             g in arb_small_grammar(),
            tokens in prop::collection::vec(prop::sample::select(vec![Tok::A, Tok::B]), 0..=3)
        ) {
            init_tracing();
            let grammar = Arc::new(Grammar::new(nt(0), g));
            let mut p = Earley::builder()
                .grammar(grammar)
                .tokens(&tokens)
                .build();

            // Predict on all applicable items
            for prod_id in 0..p.grammar.productions.len() {
                let item = Item::seed(prod_id, 0);
                if let Some(ev) = p.predict(0, item) {
                    let mut seen = crate::hasher::HashSet::default();
                    for change in ev.changes {
                        if let Change::ChartInsert { item, .. } = change {
                            prop_assert!(seen.insert(item), "duplicate item inserted");
                        }
                    }
                }
            }
        }

        // Property: the number of items added by predict should equal the number of
        // productions for the predicted non-terminal.
        #[test]
        fn chart_growth_matches_productions(
            g in arb_small_grammar(),
            tokens in prop::collection::vec(prop::sample::select(vec![Tok::A, Tok::B]), 0..=3)
        ) {
            init_tracing();
            let grammar = Arc::new(Grammar::new(nt(0), g));
             let mut p = Earley::builder()
                .grammar(grammar)
                .tokens(&tokens)
                .build();

            for prod_id in 0..p.grammar.productions.len() {
                let item = Item::seed(prod_id, 0);
                let next_symbol = item.next_symbol(p.grammar.as_ref());
                if let Some(Symbol::N(nt)) = next_symbol {
                    let num_prods = p.grammar.prod_ids_of(*nt).map_or(0, <[usize]>::len);
                    if let Some(ev) = p.predict(0, item) {
                        let num_inserts = ev.changes.iter().filter(|c| matches!(c, Change::ChartInsert { .. })).count();
                        prop_assert_eq!(num_inserts, num_prods, "chart growth mismatch");
                    }
                }
            }
        }
    }
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Scan step implementation.
//!
//! Consumes one input token and advances matching items into column `k+1`.

use super::Earley;
use crate::Span;
use crate::TokenKind;
use crate::earley::item::Item;
use crate::earley::sppf::PackedProd;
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
    /// Attempt a **scan** step for `item` in column `k`.
    ///
    /// Returns an [`Event`] with `StepKind::Scan` if it consumed the input
    /// token and inserted **at least one** new item into column `k+1`.
    /// Otherwise returns `None`.
    #[allow(dead_code)]
    pub(crate) fn scan(&mut self, k: usize, item: Item) -> Option<Event<Tok>> {
        trace!(column = k, ?item, "scan: start");

        // 1. The item must have a *terminal* immediately after the dot.
        let expected_tok = match item.next_symbol(self.grammar.as_ref())? {
            Symbol::T(tok) => *tok,
            Symbol::N(_) => {
                return None; // next symbol is a non-terminal – predictor/completer handle it
            }
        };

        // 2. Bounds check – cannot read past input.
        if k >= self.tokens.len() {
            return None;
        }

        // 3. Input token must match the expected terminal.
        let cur_tok = &self.tokens[k];
        if cur_tok != &expected_tok {
            return None; // mismatch – no scan possible
        }

        // Prepare collection of structural diffs.
        let mut changes: Changes<Tok> = Changes::<Tok>::default();

        // Create triggers vector (feature-gated)
        let triggers = new_triggers!(Trigger {
            col: k,
            item,
            note: None,
        });

        // -------------------------------------------------------------
        // Build / update SPPF structure when enabled.
        // -------------------------------------------------------------
        let (parent_sppf_id_opt, leaf_sppf_id_opt) = if self.use_sppf {
            // (a) Create or reuse the **terminal leaf** for the scanned token.
            let leaf_id = self
                .sppf
                .symbol(Symbol::T(expected_tok), Span::non_empty(k, k + 1));

            // (b) Determine the parent node that now covers the *entire* RHS
            //     prefix up to the advanced dot (inclusive of the leaf).
            let parent_id = self.build_parent_with_packed(item, k + 1, k, leaf_id, &mut changes);

            (Some(parent_id), Some(leaf_id))
        } else {
            (None, None)
        };

        // Advance the Earley item, *carrying the parent prefix pointer* when
        // the forest is enabled.
        let advanced = item.advance(parent_sppf_id_opt);

        // (the `changes` vector has already been initialised above).

        if self.insert_item(k + 1, advanced) {
            self.note_scanned();
            trace!(?advanced, "scan: inserted advanced item");
            push_change!(
                changes,
                Change::ChartInsert {
                    col: k + 1,
                    item: advanced
                }
            );

            // 5. Build SPPF terminal leaf `( 'a', k, k+1 )` when enabled.
            if self.use_sppf
                && let Some(id) = leaf_sppf_id_opt
            {
                push_change!(
                    changes,
                    Change::SppfSymbolNew {
                        id,
                        sym: Symbol::T(expected_tok),
                        i: k,
                        j: k + 1
                    }
                );

                // Attach a degenerate packed derivation so the leaf appears
                // as a *family* alternative.  Use the explicit `TerminalLeaf`
                // marker instead of a magic sentinel value.
                if self
                    .sppf
                    .add_family(id, PackedProd::TerminalLeaf, k, id, id)
                {
                    push_change!(
                        changes,
                        Change::SppfPackedNew {
                            parent: id,
                            prod: PackedProd::TerminalLeaf,
                        }
                    );
                }
            }

            return Some(Event {
                kind: StepKind::Scan,
                changes,
                triggers,
            });
        }

        None // duplicate – nothing new inserted
    }
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------
#[cfg(all(test, feature = "events"))]
mod tests {
    use super::*;
    use crate::event::{Change, StepKind};
    use crate::grammar::{Grammar, Production, Symbol};
    use crate::test_util::{Tok, init_tracing};
    use proptest::prelude::*;
    use std::sync::Arc;

    const fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    #[test]
    fn scan_consumes_matching_token_and_inserts() {
        init_tracing();
        // Grammar: A -> 'A'
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A];

        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        // Seed item A -> · 'A'  at S(0)
        let seed = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        assert!(p.insert_item(0, seed));

        // Run the scan step and verify it produced exactly one ChartInsert change.
        let ev = p
            .scan(0, seed)
            .expect("scan returned None when it should have produced an Event");
        assert_eq!(ev.kind, StepKind::Scan);

        // Extract the inserted item from the change list.
        let mut inserted_item_opt = None;
        for ch in &ev.changes {
            if let Change::ChartInsert { item, .. } = ch {
                inserted_item_opt = Some(*item);
                break;
            }
        }
        assert!(inserted_item_opt.is_some(), "missing ChartInsert change");
        let inserted_item = inserted_item_opt.expect("missing ChartInsert change");

        assert_eq!(inserted_item.dot, 1);
        assert_eq!(inserted_item.origin, 0);

        // The inserted item's SPPF pointer should refer to the parent node
        // that *covers the whole production* (because the production is now
        // complete after the scan).
        let parent_id = inserted_item
            .sppf_id
            .expect("scan must attach sppf id to advanced item");

        // Parent must have exactly one packed derivation.
        let parent_node = p.sppf().get(parent_id);
        let family = match parent_node {
            crate::earley::sppf::Node::Symbol(n) => &n.family,
            crate::earley::sppf::Node::Intermediate(n) => &n.family,
        };
        assert_eq!(
            family.len(),
            1,
            "parent node should have one packed alternative"
        );

        // Extract the right child of the packed derivation – this is the
        // **terminal leaf** we just scanned.  Verify that the leaf also has
        // exactly one packed family (TerminalLeaf).
        let leaf_id = family[0].right;
        let leaf_node = p.sppf().get(leaf_id);
        if let crate::earley::sppf::Node::Symbol(leaf_sym) = leaf_node {
            assert_eq!(
                leaf_sym.family.len(),
                1,
                "terminal leaf must have 1 packed family"
            );
        } else {
            panic!("leaf is expected to be a symbol node");
        }
        // Column 1 must now contain the advanced item.
        assert_eq!(p.chart.column(1).len(), 1);
    }

    #[test]
    fn scan_noop_on_mismatch() {
        // Grammar: A -> 'A'
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::B]; // different token

        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();
        let seed = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        p.insert_item(0, seed);
        assert!(p.scan(0, seed).is_none());
    }

    proptest! {
        #[test]
        fn scan_never_duplicates(g in crate::test_util::arb_small_grammar(), col in 0usize..3) {
            init_tracing();
            // We need a grammar that starts with a terminal to exercise scan.
            let Some(pid_t) = g.iter().position(crate::grammar::Production::starts_with_terminal) else { return Ok(()); };
            let grammar = Arc::new(Grammar::<Tok>::new(nt(0), g));
            let tokens = vec![Tok::A; col + 1];
            let seed = Item::seed(pid_t, col);
            let mut p = Earley::builder().grammar(grammar).tokens(&tokens).build();
            p.insert_item(col, seed);

            let _ = p.scan(col, seed); // maybe inserts once
            // Second call must be a no-op (duplicate advanced item).
            prop_assert!(p.scan(col, seed).is_none());
        }
    }
}

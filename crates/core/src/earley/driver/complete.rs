// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Complete step implementation.
//!
//! A **complete** action fires when an item has its dot at the *end* of the
//! production, i.e. the non-terminal on the left-hand side has just finished
//! recognising a span `[origin,k)` of the input.  This implementation looks
//! up waiters via a per-column index keyed by the next non-terminal.
//!
//! Book-keeping done here when the `events` feature is enabled:
//! • `ChartInsert`      – the advanced parent item goes into `S(k)`.
//! • `SppfSymbolNew`    – non-terminal symbol node `(lhs_nt,origin,k)`.
//!   `SppfPackedNew`    could be added later when packed derivations are wired.
//!
//! All matching parents are advanced per call; the event stream aggregates
//! their changes into a single step for deterministic tracing.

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
use crate::push_change;
use crate::{new_triggers, push_trigger};
use tracing::trace;

impl<Tok> Earley<'_, Tok>
where
    Tok: TokenKind,
{
    /// Attempt a **complete** step for `item` in column `k`.
    ///
    /// Returns an [`Event`] with `StepKind::Complete` if it managed to advance
    /// (at least) one waiting parent item into column `k`.  Otherwise returns
    /// `None` (no parents or duplicate advanced item).
    #[allow(dead_code, clippy::too_many_lines)]
    pub(crate) fn complete(&mut self, k: usize, item: Item) -> Option<Event<Tok>> {
        trace!(column = k, ?item, "complete: start");

        // 1. The item must indeed be *finished* (dot == rhs.len()).
        let prod = &self.grammar.productions[item.prod];
        if item.dot != prod.rhs.len() {
            return None; // not finished – nothing to complete
        }
        let lhs_nt = prod.lhs;

        // 2. Collect structural diffs
        let mut changes: Changes<Tok> = Changes::<Tok>::default();

        // Create triggers vector (feature-gated)
        #[cfg(feature = "events")]
        let mut triggers = new_triggers!(Trigger {
            col: k,
            item,
            note: Some("completed".into()),
        });
        #[cfg(not(feature = "events"))]
        let triggers = new_triggers!(Trigger {
            col: k,
            item,
            note: Some("completed".into()),
        });

        //------------------------------------------------------------------
        // 3. Gather *all* waiters that were expecting this non-terminal.
        //------------------------------------------------------------------
        // Collect waiters into a Vec so we can iterate over them.
        let waiters: Vec<Item> = self
            .waiters_by_col
            .get(item.origin)
            .and_then(|by_nt| by_nt.get(&lhs_nt))
            .cloned()
            .unwrap_or_default();

        if !waiters.is_empty() {
            trace!(
                origin = item.origin,
                matches = waiters.len(),
                "complete: found waiters via index"
            );
        }

        //------------------------------------------------------------------
        // 4. Advance every waiter, creating new items and SPPF links.
        //------------------------------------------------------------------
        let mut something_changed = false;

        // Child SPPF node representing the completed non-terminal span.
        let child_sppf_id = if self.use_sppf {
            Some(
                self.sppf
                    .symbol(Symbol::N(lhs_nt), Span::new(item.origin, k)),
            )
        } else {
            None
        };

        if item.origin == k {
            self.completed_nullables.insert(lhs_nt);
        }

        for &waiter in &waiters {
            // -------------------------------------------------------------
            // 4.a  Build SPPF parent + packed derivation when enabled.
            // -------------------------------------------------------------
            let parent_sppf_id_opt = if let Some(right_id) = child_sppf_id
                && self.use_sppf
            {
                // `pivot` is the split point between the prefix already recognised by `waiter`
                // and the completed `rhs_nt` symbol. That split is the *start* of `right_id`,
                // i.e. the completed item's origin.
                Some(self.build_parent_with_packed(waiter, k, item.origin, right_id, &mut changes))
            } else {
                None
            };

            // -------------------------------------------------------------
            // 4.b  Advance the waiter and insert into column k.
            // -------------------------------------------------------------
            let advanced = waiter.advance(parent_sppf_id_opt);

            if self.insert_item(k, advanced) {
                self.note_completed();
                push_change!(
                    changes,
                    Change::ChartInsert {
                        col: k,
                        item: advanced
                    }
                );
                something_changed = true;

                push_trigger!(
                    triggers,
                    Trigger {
                        col: item.origin,
                        item: waiter,
                        note: Some("waiter".into()),
                    }
                );
            }
        }
        trace!(
            waiters = waiters.len(),
            changed = something_changed,
            "complete: finished advancing waiters"
        );

        // Symbol node already created above (child_sppf_id) when needed.

        // Record SPPF symbol creation for UI when enabled.
        #[allow(clippy::used_underscore_binding)]
        if let Some(_id) = child_sppf_id
            && self.use_sppf
        {
            push_change!(
                changes,
                Change::SppfSymbolNew {
                    id: _id,
                    sym: Symbol::N(lhs_nt),
                    i: item.origin,
                    j: k,
                }
            );
        }

        if something_changed {
            Some(Event {
                kind: StepKind::Complete,
                changes,
                triggers,
            })
        } else {
            None
        }
    }
}

// -----------------------------------------------------------------------------
// Tests – kept minimal; exhaustive property tests are in test suites.
// -----------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::{Grammar, Production, Symbol};
    use crate::test_util::{Tok, init_tracing};
    use std::sync::Arc;

    fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    #[cfg(feature = "events")]
    use crate::event::{Change, StepKind};

    #[cfg(feature = "events")]
    #[test]
    fn complete_advances_waiter_and_adds_chart_item() {
        init_tracing();
        // Grammar: S → A ; A → 'a'
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(1))]),
            Production::new(nt(1), [Symbol::T(Tok::A)]),
        ];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A];
        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        // Seed S(0) with S → · A  (waiter for A)
        let waiter = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        assert!(p.insert_item(0, waiter));

        // Predict A rules & register waiter on GSS.
        let _ = p.predict(0, waiter).expect("predict produced no event");

        // Scan 'a' into column 1 (completes A)
        let a_pred_item = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        // This was inserted by predict, but we insert defensively in case predict logic changes.
        p.insert_item(0, a_pred_item);
        let a_done = p
            .scan(0, a_pred_item)
            .expect("scan failed")
            .changes
            .into_iter()
            .find_map(|chg| {
                if let Change::ChartInsert { item, .. } = chg {
                    Some(item)
                } else {
                    None
                }
            })
            .expect("expected ChartInsert from scan");

        // === under test ===
        let ev = p.complete(1, a_done).expect("complete returned None");
        assert_eq!(ev.kind, StepKind::Complete);
        // Must contain a ChartInsert for advanced waiter (S → A ·)
        let advanced_opt = ev.changes.into_iter().find_map(|chg| match chg {
            Change::ChartInsert { item, col } => (col == 1).then_some(item),
            _ => None,
        });
        let advanced = advanced_opt.expect("missing ChartInsert for advanced item");
        assert_eq!(advanced.prod, waiter.prod);
        assert_eq!(advanced.dot, waiter.dot + 1);
    }

    #[cfg(feature = "events")]
    #[test]
    fn complete_advances_multiple_waiters() {
        init_tracing();
        // Grammar: S → A A ; T → A ; A → 'a'
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(2)), Symbol::N(nt(2))]), // S → A A
            Production::new(nt(1), [Symbol::N(nt(2))]),                   // T → A
            Production::new(nt(2), [Symbol::T(Tok::A)]),                  // A → 'a'
        ];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A];
        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        // Create two different waiters for A at the same position
        let waiter1 = Item {
            prod: 0, // S → · A A
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        let waiter2 = Item {
            prod: 1, // T → · A
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        p.insert_item(0, waiter1);
        p.insert_item(0, waiter2);

        // Create a completed A item
        let completed_a = Item {
            prod: 2, // A → 'a' ·
            dot: 1,
            origin: 0,
            sppf_id: None,
        };

        // === under test ===
        let ev = p.complete(0, completed_a).expect("complete returned None");
        assert_eq!(ev.kind, StepKind::Complete);

        // Should advance both waiters in a single complete call
        let advanced_items: Vec<_> = ev
            .changes
            .into_iter()
            .filter_map(|chg| match chg {
                Change::ChartInsert { item, col } => (col == 0).then_some(item),
                _ => None,
            })
            .collect();

        assert_eq!(advanced_items.len(), 2, "Should advance both waiters");

        // Verify the specific advanced items
        let mut advanced_prods: Vec<_> = advanced_items.iter().map(|item| item.prod).collect();
        advanced_prods.sort_unstable();
        assert_eq!(
            advanced_prods,
            vec![0, 1],
            "Should advance both S and T productions"
        );
    }

    #[cfg(feature = "events")]
    #[test]
    fn complete_multiple_waiters_indexed_lookup() {
        init_tracing();
        // Grammar: S → A A ; A → 'a'
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(1)), Symbol::N(nt(1))]),
            Production::new(nt(1), [Symbol::T(Tok::A)]),
        ];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A, Tok::A];
        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        // Seed S(0) with S → · A A  (first waiter for A)
        let waiter1 = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        assert!(p.insert_item(0, waiter1));

        // Predict A rules (no GSS involved)
        let _ = p.predict(0, waiter1).expect("predict produced no event");

        // Scan first 'a' into column 1, creating S → A · A
        let a_pred_item = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        p.insert_item(0, a_pred_item);
        let _ = p.scan(0, a_pred_item).expect("scan failed");

        // The scanned item creates S → A · A which becomes a second waiter for A
        let waiter2 = Item {
            prod: 0,
            dot: 1,
            origin: 0,
            sppf_id: None,
        };
        assert!(p.insert_item(1, waiter2));

        // Predict A rules again
        let _ = p.predict(1, waiter2).expect("predict produced no event");

        // Scan second 'a' into column 2, completing A again
        let a_pred_item2 = Item {
            prod: 1,
            dot: 0,
            origin: 1,
            sppf_id: None,
        };
        p.insert_item(1, a_pred_item2);
        let a_done2 = p
            .scan(1, a_pred_item2)
            .expect("scan failed")
            .changes
            .into_iter()
            .find_map(|chg| {
                if let Change::ChartInsert { item, .. } = chg {
                    Some(item)
                } else {
                    None
                }
            })
            .expect("expected ChartInsert from scan");

        // === under test ===
        let ev = p.complete(2, a_done2).expect("complete returned None");
        assert_eq!(ev.kind, StepKind::Complete);

        // Should advance the waiter in column 2.
        let advanced_found = ev
            .changes
            .into_iter()
            .filter(|chg| matches!(chg, Change::ChartInsert { col: 2, .. }))
            .count();

        assert_eq!(advanced_found, 1, "Should advance the column-2 waiter");
    }

    // -----------------------------------------------------------------
    // Completion with ambiguous alternatives and multiple children.
    // -----------------------------------------------------------------

    /// When multiple waiters depend on the same completed child the completer
    /// must attach a packed derivation to *each* parent and emit
    /// `SppfPackedNew` for every addition.
    #[cfg(feature = "events")]
    #[test]
    fn complete_emits_packed_for_each_waiter() {
        init_tracing();
        // Grammar: S → A ; T → A ; A → 'a'
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(2))]),  // S → A
            Production::new(nt(1), [Symbol::N(nt(2))]),  // T → A
            Production::new(nt(2), [Symbol::T(Tok::A)]), // A → 'a'
        ];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A];
        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        // Seed waiters for A.
        let waiter_s = Item {
            prod: 0,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        let waiter_t = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        p.insert_item(0, waiter_s);
        p.insert_item(0, waiter_t);

        // Predict A and scan matching token into column 1.
        let _ = p.predict(0, waiter_s).expect("predict failed");
        let a_pred = Item {
            prod: 2,
            dot: 0,
            origin: 0,
            sppf_id: None,
        };
        p.insert_item(0, a_pred);
        let a_done = p
            .scan(0, a_pred)
            .expect("scan failed")
            .changes
            .into_iter()
            .find_map(|chg| {
                if let Change::ChartInsert { item, .. } = chg {
                    Some(item)
                } else {
                    None
                }
            })
            .expect("scan should insert completed A item");

        // === under test ===
        let ev = p.complete(1, a_done).expect("complete returned None");

        // Count packed derivations emitted.
        let packed_events = ev
            .changes
            .iter()
            .filter(|c| matches!(c, Change::SppfPackedNew { .. }))
            .count();
        assert_eq!(
            packed_events, 2,
            "Should emit packed derivation for each waiter"
        );

        // Every advanced item must carry an SPPF pointer to its parent node.
        for ch in &ev.changes {
            if let Change::ChartInsert { item, .. } = ch {
                assert!(
                    item.sppf_id.is_some(),
                    "advanced item must point to parent SPPF node"
                );
            }
        }
    }

    /// Completing intermediate non-terminals in a 3-symbol RHS should create
    /// *intermediate* nodes `(slot,i,k)` for partial prefixes.
    #[test]
    fn complete_creates_intermediate_nodes_for_long_rhs() {
        init_tracing();
        // Grammar:
        //   S → X Y Z
        //   X → 'A'
        //   Y → 'B'
        //   Z → 'C'
        let prods = vec![
            Production::new(
                nt(0),
                [Symbol::N(nt(1)), Symbol::N(nt(2)), Symbol::N(nt(3))],
            ), // S
            Production::new(nt(1), [Symbol::T(Tok::A)]), // X
            Production::new(nt(2), [Symbol::T(Tok::B)]), // Y
            Production::new(nt(3), [Symbol::T(Tok::C)]), // Z
        ];
        let g = Arc::new(Grammar::<Tok>::new(nt(0), prods));
        let tokens = [Tok::A, Tok::B, Tok::C];
        let mut p = Earley::builder().grammar(g).tokens(&tokens).build();

        assert!(p.recognize(), "Input should be accepted");

        // Forest must contain at least one Intermediate node (binarisation).
        let inter_exists = (0..p.sppf().len()).any(|idx| {
            matches!(
                p.sppf().get(crate::earley::sppf::SppfId(idx)),
                crate::earley::sppf::Node::Intermediate(_)
            )
        });
        assert!(
            inter_exists,
            "SPPF should contain intermediate nodes for long RHS binarisation"
        );
    }
}

// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use super::TextEarley;
use crate::Span;
use crate::TokenKind;
use crate::earley::item::Item;
use crate::grammar::{NonTerm, Symbol};
use crate::hasher::HashSet;
use crate::local_lexing::{TerminalId, TerminalLex, TextParseError};

#[cfg(feature = "events")]
use crate::event::{Change, Changes, Event, StepKind, Trigger};

impl<K, L, S> TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: crate::local_lexing::Selector<K>,
{
    fn predict(
        &mut self,
        k: usize,
        item: Item,
        completed_nullables: &HashSet<NonTerm>,
    ) -> Result<(), TextParseError<K>> {
        let Some(Symbol::N(nt)) = item.next_symbol(self.grammar.as_ref()) else {
            return Ok(());
        };
        let nt = *nt;

        #[cfg(feature = "events")]
        let mut changes = Changes::<K>::default();
        #[cfg(feature = "events")]
        let mut triggers = crate::new_triggers!();
        #[cfg(feature = "events")]
        if self.capture_events() {
            triggers.push(Trigger {
                col: k,
                item,
                note: None,
            });
        }

        #[cfg(feature = "events")]
        let mut something_changed = false;

        let prod_ids = self
            .grammar
            .prod_ids_of(nt)
            .map_or_default(<[usize]>::to_vec);
        for pid in prod_ids {
            let seed = Item::seed(pid, k);
            if self.insert_item(k, seed)? {
                self.stats.predicted_items += 1;
                #[cfg(feature = "events")]
                if self.capture_events() {
                    something_changed = true;
                    changes.push(Change::ChartInsert { col: k, item: seed });
                }
            }
        }

        if completed_nullables.contains(&nt) {
            let parent_sppf_id_opt = if self.use_sppf() {
                let right_id = self.sppf.symbol(Symbol::N(nt), Span::new(k, k));
                Some(self.build_parent_with_packed(item, k, k, right_id))
            } else {
                None
            };

            let advanced = item.advance(parent_sppf_id_opt);
            if self.insert_item(k, advanced)? {
                self.stats.predicted_items += 1;
                #[cfg(feature = "events")]
                if self.capture_events() {
                    something_changed = true;
                    changes.push(Change::ChartInsert {
                        col: k,
                        item: advanced,
                    });
                }
            }
        }

        #[cfg(feature = "events")]
        if self.capture_events() && something_changed {
            self.events.push(Event {
                kind: StepKind::Predict,
                changes,
                triggers,
            });
        }

        Ok(())
    }

    fn complete(
        &mut self,
        k: usize,
        item: Item,
        completed_nullables: &mut HashSet<NonTerm>,
    ) -> Result<(), TextParseError<K>> {
        let prod = &self.grammar.productions[item.prod];
        if item.dot != prod.rhs.len() {
            return Ok(());
        }
        let lhs_nt = prod.lhs;

        #[cfg(feature = "events")]
        let mut changes = Changes::<K>::default();
        #[cfg(feature = "events")]
        let mut triggers = crate::new_triggers!();
        #[cfg(feature = "events")]
        if self.capture_events() {
            triggers.push(Trigger {
                col: k,
                item,
                note: None,
            });
        }

        #[cfg(feature = "events")]
        let mut something_changed = false;

        let waiters: Vec<Item> = self
            .columns
            .get(&item.origin)
            .and_then(|state| state.wait_nt.get(&lhs_nt))
            .cloned()
            .unwrap_or_default();

        let child_sppf_id = if self.use_sppf() {
            Some(
                self.sppf
                    .symbol(Symbol::N(lhs_nt), Span::new(item.origin, k)),
            )
        } else {
            None
        };

        if item.origin == k {
            completed_nullables.insert(lhs_nt);
        }

        for &waiter in &waiters {
            let parent_sppf_id_opt = if let Some(right_id) = child_sppf_id
                && self.use_sppf()
            {
                Some(self.build_parent_with_packed(waiter, k, k, right_id))
            } else {
                None
            };

            let advanced = waiter.advance(parent_sppf_id_opt);
            if self.insert_item(k, advanced)? {
                self.stats.completed_items += 1;
                #[cfg(feature = "events")]
                if self.capture_events() {
                    something_changed = true;
                    changes.push(Change::ChartInsert {
                        col: k,
                        item: advanced,
                    });
                }
            }
        }

        #[cfg(feature = "events")]
        if self.capture_events() && something_changed {
            self.events.push(Event {
                kind: StepKind::Complete,
                changes,
                triggers,
            });
        }

        Ok(())
    }

    pub(super) fn closure(&mut self, k: usize) -> Result<HashSet<TerminalId>, TextParseError<K>> {
        if !self.input.is_char_boundary(k) {
            return Err(TextParseError::NonBoundaryStart { start: k });
        }

        let mut demanded: HashSet<TerminalId> = HashSet::default();
        let mut completed_nullables: HashSet<NonTerm> = HashSet::default();

        loop {
            let item_opt = self
                .columns
                .get_mut(&k)
                .and_then(|state| state.col.pop_work());
            let Some(item) = item_opt else {
                break;
            };

            // Predict when next is non-terminal.
            if matches!(item.next_symbol(self.grammar.as_ref()), Some(Symbol::N(_))) {
                self.predict(k, item, &completed_nullables)?;
                continue;
            }

            // Complete when dot at end.
            let prod = &self.grammar.productions[item.prod];
            if item.dot == prod.rhs.len() {
                self.complete(k, item, &mut completed_nullables)?;
                continue;
            }

            // Otherwise, register terminal waiter + demand.
            if let Some(Symbol::T(kind)) = item.next_symbol(self.grammar.as_ref()) {
                let Some(&tid) = self.compiled.id_of_kind.get(kind) else {
                    // Grammar terminals should have been indexed during compilation.
                    continue;
                };

                self.register_terminal_waiter(k, tid, item)?;
                demanded.insert(tid);
            }
        }

        Ok(demanded)
    }
}

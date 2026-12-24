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
use crate::earley::sppf::{PackedProd, SlotKey, SppfId};
use crate::grammar::Symbol;
use crate::local_lexing::{TerminalLex, TextParseError};

use super::super::token_set::Token;
use super::stats::TokenOrigin;

#[cfg(feature = "events")]
use crate::event::{Change, Changes, Event, StepKind, Trigger};

impl<K, L, S> TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: crate::local_lexing::Selector<K>,
{
    fn scan_token_against_waiters(
        &mut self,
        start: usize,
        token: Token,
        waiters: &[Item],
    ) -> Result<(), TextParseError<K>> {
        if waiters.is_empty() {
            return Ok(());
        }

        #[cfg(feature = "events")]
        let mut changes = Changes::<K>::default();
        #[cfg(feature = "events")]
        let mut triggers = crate::new_triggers!();
        #[cfg(feature = "events")]
        if self.capture_events() {
            for &waiter in waiters {
                triggers.push(Trigger {
                    col: start,
                    item: waiter,
                    note: None,
                });
            }
        }

        #[cfg(feature = "events")]
        let mut something_changed = false;

        let end = self.canon(token.end_raw)?;

        let leaf_id_opt = if self.use_sppf() {
            let kind = self.compiled.kinds_by_id[token.terminal.0 as usize];
            let leaf_id = self
                .sppf
                .symbol(Symbol::T(kind), Span::new(start, token.end_raw));

            // Ensure the leaf has a packed marker for visualization/traversal parity.
            let _ =
                self.sppf
                    .add_family(leaf_id, PackedProd::TerminalLeaf, start, leaf_id, leaf_id);

            Some(leaf_id)
        } else {
            None
        };

        for &waiter in waiters {
            let parent_sppf_id_opt = leaf_id_opt
                .map(|leaf_id| self.build_parent_with_packed(waiter, end, start, leaf_id));

            let advanced = waiter.advance(parent_sppf_id_opt);
            if self.insert_item(end, advanced)? {
                self.stats.scanned_items += 1;
                self.active_positions.insert(end);
                #[cfg(feature = "events")]
                if self.capture_events() {
                    something_changed = true;
                    changes.push(Change::ChartInsert {
                        col: end,
                        item: advanced,
                    });
                }
            }
        }

        #[cfg(feature = "events")]
        if self.capture_events() && something_changed {
            self.events.push(Event {
                kind: StepKind::Scan,
                changes,
                triggers,
            });
        }

        Ok(())
    }

    pub(super) fn admit_token(
        &mut self,
        start: usize,
        token: Token,
        origin: TokenOrigin,
    ) -> Result<(bool, bool), TextParseError<K>> {
        let (admitted, waiters, tokens_at_pos) = {
            let state = self.ensure_column_mut(start)?;
            if !state.tokens.admit(token) {
                return Ok((false, false));
            }

            let waiters = state
                .wait_tok
                .get(&token.terminal)
                .cloned()
                .unwrap_or_default();
            let advances_any_waiter = !waiters.is_empty();
            (true, (waiters, advances_any_waiter), state.tokens.len())
        };

        if admitted {
            self.stats.tokens_admitted_total += 1;
            match origin {
                TokenOrigin::Demanded => self.stats.tokens_admitted_demanded += 1,
                TokenOrigin::Cohort => self.stats.tokens_admitted_cohort += 1,
                TokenOrigin::Global => self.stats.tokens_admitted_global += 1,
            }

            if let Some(max) = self.limits.tokens_total_max
                && self.stats.tokens_admitted_total > max
            {
                return Err(TextParseError::LimitsExceeded {
                    limit: crate::local_lexing::TextLimitKind::TokensTotal,
                    observed: self.stats.tokens_admitted_total,
                    max,
                    position: Some(start),
                });
            }

            if let Some(max) = self.limits.max_tokens_per_position
                && tokens_at_pos > max
            {
                return Err(TextParseError::LimitsExceeded {
                    limit: crate::local_lexing::TextLimitKind::TokensPerPosition,
                    observed: tokens_at_pos,
                    max,
                    position: Some(start),
                });
            }
        }

        let (waiters, advances_any_waiter) = waiters;
        self.scan_token_against_waiters(start, token, &waiters)?;
        Ok((admitted, advances_any_waiter))
    }

    pub(super) fn register_terminal_waiter(
        &mut self,
        start: usize,
        terminal: crate::local_lexing::TerminalId,
        waiter: Item,
    ) -> Result<(), TextParseError<K>> {
        let (existing_tokens, bucket_len) = {
            let state = self.ensure_column_mut(start)?;
            let existing = state.tokens.tokens_for_terminal(terminal).to_vec();

            let bucket = state.wait_tok.entry(terminal).or_default();
            bucket.push(waiter);
            (existing, bucket.len())
        };

        self.stats.max_wait_tok_bucket = self.stats.max_wait_tok_bucket.max(bucket_len);

        let waiters = [waiter];
        for tok in existing_tokens {
            self.scan_token_against_waiters(start, tok, &waiters)?;
        }

        Ok(())
    }

    pub(super) fn build_parent_with_packed(
        &mut self,
        waiter: Item,
        end: usize,
        pivot: usize,
        right_id: SppfId,
    ) -> SppfId {
        let prod_rhs_len = self.grammar.productions[waiter.prod].rhs.len();
        let advanced_dot = waiter.dot + 1;

        let parent_id = if advanced_dot == prod_rhs_len {
            let waiter_lhs = self.grammar.productions[waiter.prod].lhs;
            self.sppf
                .symbol(Symbol::N(waiter_lhs), Span::new(waiter.origin, end))
        } else {
            let slot = SlotKey {
                prod: waiter.prod,
                dot: advanced_dot,
            };
            self.sppf.intermediate(slot, Span::new(waiter.origin, end))
        };

        let left_id = waiter.sppf_id.unwrap_or(right_id);
        let _ = self.sppf.add_family(
            parent_id,
            PackedProd::Normal(waiter.prod),
            pivot,
            left_id,
            right_id,
        );

        parent_id
    }
}

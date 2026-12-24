// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

mod accept;
mod canon;
mod closure;
mod lex;
mod lex_select;
mod scan;
mod stats;

use super::token_set::TokenSet;
use crate::TokenKind;
use crate::earley::chart::Column;
use crate::earley::item::Item;
use crate::earley::sppf::Sppf;
#[cfg(feature = "events")]
use crate::event::Event;
#[cfg(feature = "events")]
use crate::event::StepKind;
use crate::grammar::{Grammar, NonTerm, Symbol};
use crate::hasher::HashMap;
use crate::local_lexing::TextLimitKind;
use crate::local_lexing::{CompiledLex, TerminalId, TerminalLex, TextParseError};
pub(super) use stats::TextLimits;
use stats::TextStats;
use std::collections::BTreeSet;
use std::sync::Arc;

use self::lex_select::{ConsiderSet, EndFilter, TierFilter};

#[derive(Debug, Default)]
struct ColumnState {
    col: Column,
    wait_nt: HashMap<NonTerm, Vec<Item>>,
    wait_tok: HashMap<TerminalId, Vec<Item>>,
    tokens: TokenSet,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct TextEarleyFlags(u8);

impl TextEarleyFlags {
    const USE_SPPF: u8 = 1 << 0;
    const ALLOW_EPSILON: u8 = 1 << 1;
    const ENABLE_ERROR_TIER: u8 = 1 << 2;

    #[cfg(feature = "events")]
    const CAPTURE_EVENTS: u8 = 1 << 3;

    pub(super) const fn new(use_sppf: bool, allow_epsilon: bool, enable_error_tier: bool) -> Self {
        let mut bits = 0u8;
        if use_sppf {
            bits |= Self::USE_SPPF;
        }
        if allow_epsilon {
            bits |= Self::ALLOW_EPSILON;
        }
        if enable_error_tier {
            bits |= Self::ENABLE_ERROR_TIER;
        }
        Self(bits)
    }

    #[cfg(feature = "events")]
    pub(super) const fn with_capture_events(mut self, capture_events: bool) -> Self {
        if capture_events {
            self.0 |= Self::CAPTURE_EVENTS;
        } else {
            self.0 &= !Self::CAPTURE_EVENTS;
        }
        self
    }

    const fn use_sppf(self) -> bool {
        self.0 & Self::USE_SPPF != 0
    }

    const fn allow_epsilon(self) -> bool {
        self.0 & Self::ALLOW_EPSILON != 0
    }

    const fn enable_error_tier(self) -> bool {
        self.0 & Self::ENABLE_ERROR_TIER != 0
    }

    #[cfg(feature = "events")]
    const fn capture_events(self) -> bool {
        self.0 & Self::CAPTURE_EVENTS != 0
    }
}

pub(super) struct TextEarleyArtifacts<K>
where
    K: TokenKind,
{
    pub(super) sppf: Sppf<K>,
    #[cfg(feature = "events")]
    pub(super) events: Vec<Event<K>>,
}

pub(super) struct TextEarley<'a, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: super::super::Selector<K>,
{
    grammar: Arc<Grammar<K>>,
    input: &'a str,
    lexer: &'a mut L,
    selector: &'a mut S,
    compiled: CompiledLex<K>,
    flags: TextEarleyFlags,
    start_pos: usize,

    columns: HashMap<usize, ColumnState>,
    active_positions: BTreeSet<usize>,
    lex_cache: HashMap<(TerminalId, usize), Arc<[usize]>>,
    canon_cache: HashMap<usize, usize>,
    limits: TextLimits,
    stats: TextStats,
    sppf: Sppf<K>,
    #[cfg(feature = "events")]
    events: Vec<Event<K>>,
}

impl<'a, K, L, S> TextEarley<'a, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: super::super::Selector<K>,
{
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        grammar: Arc<Grammar<K>>,
        input: &'a str,
        lexer: &'a mut L,
        selector: &'a mut S,
        compiled: CompiledLex<K>,
        limits: TextLimits,
        flags: TextEarleyFlags,
    ) -> Self {
        Self {
            grammar,
            input,
            lexer,
            selector,
            compiled,
            flags,
            start_pos: 0,
            columns: HashMap::default(),
            active_positions: BTreeSet::new(),
            lex_cache: HashMap::default(),
            canon_cache: HashMap::default(),
            limits,
            stats: TextStats::default(),
            sppf: Sppf::new(),
            #[cfg(feature = "events")]
            events: Vec::new(),
        }
    }

    pub(super) const fn start_pos(&self) -> usize {
        self.start_pos
    }

    const fn use_sppf(&self) -> bool {
        self.flags.use_sppf()
    }

    const fn allow_epsilon(&self) -> bool {
        self.flags.allow_epsilon()
    }

    const fn enable_error_tier(&self) -> bool {
        self.flags.enable_error_tier()
    }

    #[cfg(feature = "events")]
    const fn capture_events(&self) -> bool {
        self.flags.capture_events()
    }

    fn ensure_column_mut(&mut self, pos: usize) -> Result<&mut ColumnState, TextParseError<K>> {
        use std::collections::hash_map::Entry;

        let cur_len = self.columns.len();
        match self.columns.entry(pos) {
            Entry::Occupied(entry) => Ok(entry.into_mut()),
            Entry::Vacant(entry) => {
                let next_len = cur_len + 1;
                if let Some(max) = self.limits.max_active_positions
                    && next_len > max
                {
                    return Err(TextParseError::LimitsExceeded {
                        limit: TextLimitKind::ActivePositions,
                        observed: next_len,
                        max,
                        position: Some(pos),
                    });
                }

                let state = entry.insert(ColumnState::default());
                self.stats.max_active_positions = self.stats.max_active_positions.max(next_len);
                Ok(state)
            }
        }
    }

    fn insert_item(&mut self, pos: usize, item: Item) -> Result<bool, TextParseError<K>> {
        let next_nt = match item.next_symbol(self.grammar.as_ref()) {
            Some(Symbol::N(nt)) => Some(*nt),
            _ => None,
        };

        let state = self.ensure_column_mut(pos)?;
        if !state.col.insert(item) {
            return Ok(false);
        }

        if let Some(nt) = next_nt {
            state.wait_nt.entry(nt).or_default().push(item);
        }

        Ok(true)
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn recognize(&mut self) -> Result<bool, TextParseError<K>> {
        if !self.input.is_char_boundary(0) {
            return Err(TextParseError::NonBoundaryStart { start: 0 });
        }

        let start_pos = self.canon(0)?;
        self.start_pos = start_pos;

        // Seed start productions at the canonical start position.
        #[cfg(feature = "events")]
        let mut start_changes = crate::event::Changes::<K>::default();

        let prod_ids = self
            .grammar
            .prod_ids_of(self.grammar.start)
            .map_or_default(<[usize]>::to_vec);
        for pid in prod_ids {
            let seed = Item::seed(pid, start_pos);
            if self.insert_item(start_pos, seed)? {
                #[cfg(feature = "events")]
                if self.capture_events() {
                    start_changes.push(crate::event::Change::ChartInsert {
                        col: start_pos,
                        item: seed,
                    });
                }
            }
        }
        self.active_positions.insert(start_pos);

        #[cfg(feature = "events")]
        if self.capture_events() {
            self.events.push(crate::event::Event {
                kind: StepKind::Start,
                changes: start_changes,
                triggers: crate::new_triggers!(),
            });
        }

        while let Some(&k) = self.active_positions.iter().next() {
            let _ = self.active_positions.remove(&k);

            let demanded = self.closure(k)?;

            if self.allow_epsilon() {
                // Pass B (recovery): ε-closure happens before any non-ε selection.
                let mut normal_admitted = false;
                let mut normal_advanced = false;
                for tok in self.lex_select_filtered(
                    k,
                    &demanded,
                    ConsiderSet::DemandedOnly,
                    TierFilter::NormalOnly,
                    EndFilter::EpsilonOnly,
                )? {
                    let (admitted, advanced) = self.admit_token(k, tok.token, tok.origin)?;
                    normal_admitted |= admitted;
                    normal_advanced |= admitted && advanced;
                }

                if !normal_admitted || !normal_advanced {
                    for tok in self.lex_select_filtered(
                        k,
                        &demanded,
                        ConsiderSet::DemandedOnly,
                        TierFilter::ErrorOnly,
                        EndFilter::EpsilonOnly,
                    )? {
                        let _ = self.admit_token(k, tok.token, tok.origin)?;
                    }
                }

                // If ε scanning inserted new items at `k`, revisit `k` and do NOT run
                // non-ε maximal munch yet.
                if self.active_positions.contains(&k) {
                    continue;
                }

                let mut non_eps_admitted = false;
                let mut non_eps_advanced = false;
                for tok in self.lex_select_filtered(
                    k,
                    &demanded,
                    ConsiderSet::WithCompetitors,
                    TierFilter::NormalOnly,
                    EndFilter::NonEpsilonOnly,
                )? {
                    let (admitted, advanced) = self.admit_token(k, tok.token, tok.origin)?;
                    non_eps_admitted |= admitted;
                    non_eps_advanced |= admitted && advanced;
                }

                if !non_eps_admitted || !non_eps_advanced {
                    for tok in self.lex_select_filtered(
                        k,
                        &demanded,
                        ConsiderSet::WithCompetitors,
                        TierFilter::ErrorOnly,
                        EndFilter::NonEpsilonOnly,
                    )? {
                        let _ = self.admit_token(k, tok.token, tok.origin)?;
                    }
                }
            } else {
                // Pass A (Strict): ignore error-tier terminals and disallow ε tokens.
                for tok in self.lex_select_filtered(
                    k,
                    &demanded,
                    ConsiderSet::WithCompetitors,
                    TierFilter::NormalOnly,
                    EndFilter::NonEpsilonOnly,
                )? {
                    let _ = self.admit_token(k, tok.token, tok.origin)?;
                }
            }
        }

        let end_pos = self.canon(self.input.len())?;
        let accepted = self.is_accepted(end_pos);

        #[cfg(feature = "events")]
        if self.capture_events() {
            self.events.push(crate::event::Event {
                kind: StepKind::Done,
                changes: crate::event::Changes::<K>::default(),
                triggers: crate::new_triggers!(),
            });
        }

        Ok(accepted)
    }

    pub(super) fn into_artifacts(self) -> TextEarleyArtifacts<K> {
        TextEarleyArtifacts {
            sppf: self.sppf,
            #[cfg(feature = "events")]
            events: self.events,
        }
    }
}

#[cfg(test)]
mod tests;

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::super::token_set::Token;
use super::stats::{SelectedToken, TokenOrigin};
use super::{TerminalId, TerminalLex, TextEarley, TextParseError};
use crate::TokenKind;
use crate::hasher::{HashMap, HashSet};
use crate::local_lexing::{Lexed, Selector, TerminalTier};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TierFilter {
    NormalOnly,
    ErrorOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EndFilter {
    EpsilonOnly,
    NonEpsilonOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConsiderSet {
    DemandedOnly,
    WithCompetitors,
}

impl<K, L, S> TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: Selector<K>,
{
    fn bump_origin(
        origins: &mut HashMap<TerminalId, TokenOrigin>,
        terminal: TerminalId,
        origin: TokenOrigin,
    ) {
        match origins.get(&terminal).copied() {
            None => {
                origins.insert(terminal, origin);
            }
            Some(prev) if origin.rank() > prev.rank() => {
                origins.insert(terminal, origin);
            }
            _ => {}
        }
    }

    fn terminals_to_consider(
        &self,
        demanded: &HashSet<TerminalId>,
        consider: ConsiderSet,
        tier_filter: TierFilter,
    ) -> (Vec<TerminalId>, HashMap<TerminalId, TokenOrigin>) {
        let mut origins: HashMap<TerminalId, TokenOrigin> = HashMap::default();

        let tier_of = |tid: TerminalId| self.compiled.policy.tier_by_terminal[tid.0 as usize];
        let tier_matches = |tid: TerminalId| match tier_filter {
            TierFilter::NormalOnly => tier_of(tid) == TerminalTier::Normal,
            TierFilter::ErrorOnly => {
                self.enable_error_tier() && tier_of(tid) == TerminalTier::Error
            }
        };

        if consider == ConsiderSet::WithCompetitors {
            for &tid in &self.compiled.policy.global {
                if tier_matches(tid) {
                    origins.insert(tid, TokenOrigin::Global);
                }
            }

            for &tid in demanded {
                if let Some(Some(cohort_idx)) = self.compiled.policy.cohort_of.get(tid.0 as usize) {
                    for member in self.compiled.policy.cohorts[*cohort_idx]
                        .iter()
                        .copied()
                        .filter(|member| tier_matches(*member))
                    {
                        Self::bump_origin(&mut origins, member, TokenOrigin::Cohort);
                    }
                }

                if tier_matches(tid) {
                    Self::bump_origin(&mut origins, tid, TokenOrigin::Demanded);
                }
            }
        } else {
            for &tid in demanded {
                if tier_matches(tid) {
                    Self::bump_origin(&mut origins, tid, TokenOrigin::Demanded);
                }
            }
        }

        let mut terminals: Vec<TerminalId> = origins.keys().copied().collect();
        terminals.sort_unstable();
        (terminals, origins)
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn lex_select_filtered(
        &mut self,
        start: usize,
        demanded: &HashSet<TerminalId>,
        consider: ConsiderSet,
        tier_filter: TierFilter,
        end_filter: EndFilter,
    ) -> Result<Vec<SelectedToken>, TextParseError<K>> {
        let (terminals, origins) = self.terminals_to_consider(demanded, consider, tier_filter);

        let mut candidates: Vec<(TerminalId, usize)> = Vec::new();
        let mut tmp: Vec<Lexed<K>> = Vec::new();
        for tid in terminals {
            let ends = self.lex_ends_for_terminal(tid, start, &mut tmp)?;
            for &end_raw in ends.iter() {
                match end_filter {
                    EndFilter::EpsilonOnly if end_raw != start => continue,
                    EndFilter::NonEpsilonOnly if end_raw <= start => continue,
                    _ => {}
                }
                candidates.push((tid, end_raw));
            }
        }

        self.stats.lex_candidates_total += candidates.len();

        if candidates.is_empty() {
            return Ok(Vec::new());
        }

        let candidate_set: HashSet<(TerminalId, usize)> = candidates.iter().copied().collect();

        let mut public_candidates: Vec<Lexed<K>> = Vec::with_capacity(candidates.len());
        for (tid, end) in &candidates {
            public_candidates.push(Lexed {
                kind: self.compiled.kinds_by_id[tid.0 as usize],
                end: *end,
            });
        }

        let mut selected: Vec<Lexed<K>> = Vec::new();
        self.selector.select_at(
            start,
            &self.compiled.selector_meta,
            &public_candidates,
            &mut selected,
        );

        if selected.is_empty() {
            return Ok(Vec::new());
        }

        let mut out: Vec<SelectedToken> = Vec::new();
        let mut seen: HashSet<(TerminalId, usize)> = HashSet::default();

        for tok in selected {
            let kind = tok.kind;
            let terminal = *self
                .compiled
                .id_of_kind
                .get(&kind)
                .ok_or(TextParseError::SelectorUnknownTerminal { kind })?;

            let key = (terminal, tok.end);
            if !candidate_set.contains(&key) {
                return Err(TextParseError::SelectorReturnedNonCandidate {
                    kind: tok.kind,
                    start,
                    end: tok.end,
                });
            }

            if seen.insert(key) {
                let origin = origins
                    .get(&terminal)
                    .copied()
                    .unwrap_or(TokenOrigin::Demanded);
                out.push(SelectedToken {
                    origin,
                    token: Token {
                        terminal,
                        end_raw: tok.end,
                    },
                });
            }
        }

        Ok(out)
    }
}

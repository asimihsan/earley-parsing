// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;
use crate::local_lexing::{Selector, TerminalLex};
use crate::parser::{ParseStats, ParseStatsMode, TextParseStats};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenOrigin {
    Demanded,
    Cohort,
    Global,
}

impl TokenOrigin {
    pub(super) const fn rank(self) -> u8 {
        match self {
            Self::Global => 0,
            Self::Cohort => 1,
            Self::Demanded => 2,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct TextStats {
    pub(super) lex_calls: usize,
    pub(super) lex_candidates_total: usize,

    pub(super) tokens_admitted_total: usize,
    pub(super) tokens_admitted_demanded: usize,
    pub(super) tokens_admitted_cohort: usize,
    pub(super) tokens_admitted_global: usize,

    pub(super) max_active_positions: usize,
    pub(super) max_wait_tok_bucket: usize,

    pub(super) predicted_items: usize,
    pub(super) scanned_items: usize,
    pub(super) completed_items: usize,
}

#[derive(Debug, Clone, Copy)]
pub(in super::super) struct TextLimits {
    pub(super) max_tokens_per_position: Option<usize>,
    pub(super) tokens_total_max: Option<usize>,
    pub(super) max_active_positions: Option<usize>,
}

impl TextLimits {
    pub(in super::super) const fn new(
        max_tokens_per_position: Option<usize>,
        max_tokens_total: Option<usize>,
        max_active_positions: Option<usize>,
    ) -> Self {
        Self {
            max_tokens_per_position,
            tokens_total_max: max_tokens_total,
            max_active_positions,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SelectedToken {
    pub(super) origin: TokenOrigin,
    pub(super) token: super::super::token_set::Token,
}

impl<K, L, S> super::TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: Selector<K>,
{
    pub(in super::super) fn stats(&self) -> ParseStats {
        let chart_columns = self.columns.len();
        let max_active_positions = self.stats.max_active_positions.max(chart_columns);

        let mut max_column_len = 0usize;
        let mut total_items = 0usize;
        for state in self.columns.values() {
            let len = state.col.len();
            total_items += len;
            max_column_len = max_column_len.max(len);
        }

        ParseStats {
            chart_columns,
            max_column_len,
            total_items,
            completed_items: self.stats.completed_items,
            predicted_items: self.stats.predicted_items,
            scanned_items: self.stats.scanned_items,
            sppf_nodes: self.sppf.len(),
            sppf_edges: self.sppf.edge_count(),
            mode: ParseStatsMode::Text(TextParseStats {
                lex_calls: self.stats.lex_calls,
                lex_candidates_total: self.stats.lex_candidates_total,
                tokens_admitted_total: self.stats.tokens_admitted_total,
                tokens_admitted_demanded: self.stats.tokens_admitted_demanded,
                tokens_admitted_cohort: self.stats.tokens_admitted_cohort,
                tokens_admitted_global: self.stats.tokens_admitted_global,
                active_positions: chart_columns,
                max_active_positions,
                max_wait_tok_bucket: self.stats.max_wait_tok_bucket,
            }),
        }
    }
}

// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

/// Mode tag for parse statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseStatsMode {
    /// Token-stream parsing via [`crate::parser::Parser::parse`].
    TokenStream,
    /// Legacy text-mode parsing via [`crate::parser::Parser::parse_text_unbounded`].
    Text(TextParseStats),
}

/// Text-mode-only parse statistics (local-lexing instrumentation + caps).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextParseStats {
    /// Number of per-terminal lexing calls performed (cache misses only).
    pub lex_calls: usize,

    /// Total number of token candidates considered by selection across the run.
    ///
    /// This counts deduplicated `(terminal, end)` candidates produced by lexing
    /// for terminals that were considered at a position.
    pub lex_candidates_total: usize,

    /// Total number of tokens admitted into the chart across all positions.
    pub tokens_admitted_total: usize,

    /// Tokens admitted due to directly demanded terminals at a position.
    pub tokens_admitted_demanded: usize,

    /// Tokens admitted due to cohort expansion from demanded terminals.
    pub tokens_admitted_cohort: usize,

    /// Tokens admitted due to globally-considered terminals.
    pub tokens_admitted_global: usize,

    /// Number of sparse chart positions (columns) allocated for this run.
    pub active_positions: usize,

    /// Peak number of sparse chart positions (columns) allocated during the run.
    pub max_active_positions: usize,

    /// Largest waiter bucket size for any terminal at any position.
    pub max_wait_tok_bucket: usize,
}

/// Deterministic parse statistics collected during a parse run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseStats {
    /// Number of chart columns allocated for this run.
    ///
    /// - Token-stream mode: `tokens.len() + 1` (dense chart)
    /// - Text mode: number of active sparse columns
    pub chart_columns: usize,

    /// Maximum number of items in any column.
    pub max_column_len: usize,

    /// Total number of items across all columns.
    pub total_items: usize,

    /// Number of items inserted by complete steps.
    pub completed_items: usize,

    /// Number of items inserted by predict steps.
    pub predicted_items: usize,

    /// Number of items inserted by scan steps.
    pub scanned_items: usize,

    /// Number of SPPF nodes created (0 when SPPF disabled).
    pub sppf_nodes: usize,

    /// Number of SPPF packed edges created (0 when SPPF disabled).
    pub sppf_edges: usize,

    /// Mode-specific statistics (text-only stats require explicit handling).
    pub mode: ParseStatsMode,
}

impl ParseStats {
    /// Return the text-mode stats, if this run was [`ParseStatsMode::Text`].
    #[must_use]
    pub const fn text(&self) -> Option<&TextParseStats> {
        match &self.mode {
            ParseStatsMode::Text(stats) => Some(stats),
            ParseStatsMode::TokenStream => None,
        }
    }
}

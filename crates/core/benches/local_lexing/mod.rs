#![allow(missing_docs)]
#![allow(clippy::expect_used)]
#![allow(clippy::missing_docs_in_private_items)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0
//! Deterministic-stats benchmarks for text-mode local lexing.

use criterion::{Criterion, criterion_group};
use earley_parsing_core::{ParseStats, ParseStatsMode};

mod operator_cohort;
mod recovery_two_pass;
mod soft_keyword;

fn format_stats(stats: ParseStats) -> String {
    let base = format!(
        "columns={} max_col={} total_items={} predicted={} scanned={} completed={} sppf_nodes={} sppf_edges={}",
        stats.chart_columns,
        stats.max_column_len,
        stats.total_items,
        stats.predicted_items,
        stats.scanned_items,
        stats.completed_items,
        stats.sppf_nodes,
        stats.sppf_edges
    );

    let ParseStatsMode::Text(text) = stats.mode else {
        return base;
    };

    format!(
        "{base} lex_calls={} lex_candidates_total={} tokens_admitted_total={} admitted_demanded={} admitted_cohort={} admitted_global={} active_positions={} max_active_positions={} max_wait_tok_bucket={}",
        text.lex_calls,
        text.lex_candidates_total,
        text.tokens_admitted_total,
        text.tokens_admitted_demanded,
        text.tokens_admitted_cohort,
        text.tokens_admitted_global,
        text.active_positions,
        text.max_active_positions,
        text.max_wait_tok_bucket
    )
}

#[derive(Clone, Copy, Debug)]
enum SelectorKind {
    LongestThenPriority,
    AllMaximalByLength,
    KeepAll,
}

criterion_group!(
    name = benches;
    config = Criterion::default();
    targets =
        soft_keyword::soft_keyword,
        operator_cohort::operator_cohort,
        recovery_two_pass::recovery_two_pass
);

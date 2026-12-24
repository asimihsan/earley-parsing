// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Earley **driver** – the orchestrator that runs the predict / scan / complete
//! fix-point loop.
//!
//! Responsibilities:
//! 1. Maintain the current input index `k` and a work-queue of newly added
//!    [`Item`](super::item::Item)s.
//! 2. Mutate the [`Chart`](super::chart) by inserting items, deduplicated per
//!    column.
//! 3. On *scan* produce next-row items and push them onto the queue for
//!    `k+1`.
//! 4. On *complete* find waiting items in the chart, advance
//!    them, and create / extend [`SPPF`](super::sppf) nodes so the parse forest
//!    grows in tandem.
//!
//! The driver is intentionally **stateless** with respect to grammar: it holds a
//! shared `&Grammar` reference so multiple parses can reuse the same compiled
//! grammar without re-allocation.

pub mod complete;
pub mod predict;
pub mod scan;

use super::sppf::ParseCount;
use super::{
    chart::Chart,
    item::{Item, PrettyItem},
    sppf::Sppf,
};
use crate::TokenKind;
use crate::event::{Changes, Event, StepKind};
use crate::grammar::{Grammar, NonTerm, Symbol};
use crate::hasher::{HashMap, HashSet};
#[cfg(feature = "events")]
use crate::new_triggers;
use crate::parser::{ParseStats, ParseStatsMode, RejectionInfo};
use std::sync::Arc;
use tracing::trace;

/// The core Earley parser driver.
#[derive(Debug, bon::Builder)]
pub struct Earley<'a, Tok>
where
    Tok: TokenKind,
{
    /// The grammar to parse.
    grammar: Arc<Grammar<Tok>>,

    /// The input tokens.
    tokens: &'a [Tok],

    /// Capture per-step Event list (only when compiled with `--features events`).
    #[cfg_attr(not(feature = "events"), builder(setter(skip)))]
    #[cfg(feature = "events")]
    #[builder(default = true)]
    capture_events: bool,

    /// Persist SPPF for visualisation? (default = true)
    #[builder(default = true)]
    use_sppf: bool,

    /// Collect deterministic parse stats for this run.
    #[builder(default = false)]
    collect_stats: bool,

    /// Per-step item counts (used when `collect_stats` is enabled).
    #[builder(skip)]
    stats: StepCounts,

    /// Event storage (only available when compiled with `--features events`).
    #[cfg(feature = "events")]
    #[builder(default = Vec::new())]
    events: Vec<Event<Tok>>,

    /// The chart to store the items.
    #[builder(default = Chart::new(tokens.len()))]
    chart: Chart,

    /// Per-column waiter index: next nonterminal -> waiting items.
    #[builder(default = vec![HashMap::default(); tokens.len() + 1])]
    waiters_by_col: Vec<HashMap<NonTerm, Vec<Item>>>,

    /// Nullable nonterminals completed in the current column (Aycock–Horspool).
    #[builder(default = HashSet::default())]
    completed_nullables: HashSet<NonTerm>,

    /// The SPPF to store the items.
    #[builder(default = Sppf::new())]
    sppf: Sppf<Tok>,
}

/// Extracted artifacts from a completed Earley parse.
pub struct EarleyArtifacts<Tok>
where
    Tok: TokenKind,
{
    pub sppf: Sppf<Tok>,
    #[cfg(feature = "events")]
    pub events: Vec<Event<Tok>>,
}

#[derive(Debug, Default, Clone, Copy)]
struct StepCounts {
    predicted: usize,
    scanned: usize,
    completed: usize,
}

impl<Tok> Earley<'_, Tok>
where
    Tok: TokenKind,
{
    /// Run the Earley parsing algorithm to recognize the input string.
    ///
    /// Returns `true` if the input is accepted by the grammar, `false` otherwise.
    /// An input is accepted if there exists an item of the form:
    /// `(S' → S •, 0)` in `S(n)`.
    pub fn recognize(&mut self) -> bool {
        // Capture initial seeding as part of Start event
        let mut start_changes = Changes::<Tok>::default();
        #[cfg(not(feature = "events"))]
        let _ = &mut start_changes;

        // Seed the initial items and capture them
        let prod_ids = self
            .grammar
            .prod_ids_of(self.grammar.start)
            .map_or_default(<[usize]>::to_vec);
        for pid in prod_ids {
            let seed = Item::seed(pid, 0);
            if self.insert_item(0, seed) {
                #[cfg(feature = "events")]
                {
                    use crate::event::Change;
                    start_changes.push(Change::ChartInsert { col: 0, item: seed });
                }
            }
        }

        // Push synthetic Start event with initial items
        self.push_event(StepKind::Start, start_changes);

        for k in 0..=self.tokens.len() {
            self.completed_nullables.clear();
            trace!(column = k, "Processing column");

            while let Some(item) = self.chart.pop_work(k) {
                trace!(column = k, ?item, "Processing item");

                // Try predict first
                if let Some(event) = self.predict(k, item) {
                    trace!(column = k, ?event, "Item was predicted");
                    self.push_event_struct(event);
                    continue;
                }

                // Try scan if we're not at the last column
                if k < self.tokens.len()
                    && let Some(event) = self.scan(k, item)
                {
                    trace!(column = k, ?event, "Item was scanned");
                    self.push_event_struct(event);
                    continue;
                }

                // Try complete
                if let Some(event) = self.complete(k, item) {
                    trace!(column = k, ?event, "Item was completed");
                    self.push_event_struct(event);
                    continue;
                }

                trace!(column = k, ?item, "Item produced no action");
            }
            trace!(column = k, "No more work");
        }

        let accepted = self.is_accepted();

        // Push synthetic Done event when event capture is enabled
        self.push_event(StepKind::Done, Changes::default());

        trace!(accepted, "Recognition finished");
        accepted
    }

    fn is_accepted(&self) -> bool {
        let n = self.tokens.len();
        self.chart.column(n).iter().any(|item| {
            let prod = &self.grammar.productions[item.prod];
            item.origin == 0 && prod.lhs == self.grammar.start && item.dot == prod.rhs.len()
        })
    }

    /// Insert `item` into `col` and update waiter index if applicable.
    fn insert_item(&mut self, col: usize, item: Item) -> bool {
        if self.chart.insert(col, item) {
            if let Some(Symbol::N(nt)) = item.next_symbol(self.grammar.as_ref()) {
                self.waiters_by_col[col].entry(*nt).or_default().push(item);
            }
            true
        } else {
            false
        }
    }

    const fn note_predicted(&mut self) {
        if self.collect_stats {
            self.stats.predicted += 1;
        }
    }

    const fn note_scanned(&mut self) {
        if self.collect_stats {
            self.stats.scanned += 1;
        }
    }

    const fn note_completed(&mut self) {
        if self.collect_stats {
            self.stats.completed += 1;
        }
    }

    /// Build parent SPPF node and attach a packed derivation for an advance.
    fn build_parent_with_packed(
        &mut self,
        waiter: Item,
        end: usize,
        pivot: usize,
        right_id: super::sppf::SppfId,
        changes: &mut Changes<Tok>,
    ) -> super::sppf::SppfId {
        #[cfg(not(feature = "events"))]
        let _ = &mut *changes;
        let prod_rhs_len = self.grammar.productions[waiter.prod].rhs.len();
        let advanced_dot = waiter.dot + 1;

        let parent_id = if advanced_dot == prod_rhs_len {
            let waiter_lhs = self.grammar.productions[waiter.prod].lhs;
            self.sppf
                .symbol(Symbol::N(waiter_lhs), crate::Span::new(waiter.origin, end))
        } else {
            let slot = super::sppf::SlotKey {
                prod: waiter.prod,
                dot: advanced_dot,
            };
            self.sppf
                .intermediate(slot, crate::Span::new(waiter.origin, end))
        };

        let left_id = waiter.sppf_id.unwrap_or(right_id);

        if self.sppf.add_family(
            parent_id,
            super::sppf::PackedProd::Normal(waiter.prod),
            pivot,
            left_id,
            right_id,
        ) {
            crate::push_change!(
                changes,
                crate::event::Change::SppfPackedNew {
                    parent: parent_id,
                    prod: super::sppf::PackedProd::Normal(waiter.prod),
                }
            );
        }

        parent_id
    }

    /// Expose immutable reference to the SPPF – *testing & visualisation only*.
    #[allow(dead_code)]
    #[must_use]
    pub const fn sppf(&self) -> &Sppf<Tok> {
        &self.sppf
    }

    /// Get the parse count for the root symbol.
    ///
    /// Returns the number of parse trees represented by the SPPF.
    /// This is useful for determining if the input is unambiguous (One),
    /// ambiguous (Many), or not accepted by the grammar (Zero).
    #[must_use]
    pub fn parse_count(&self) -> ParseCount {
        let root_sym = Symbol::N(self.grammar.start);
        let n = self.tokens.len();
        self.sppf
            .root(root_sym, n)
            .map_or(ParseCount::Zero, |root_id| self.sppf.parse_count(root_id))
    }

    pub(crate) fn rejection_info(&self) -> RejectionInfo<Tok> {
        let mut position = 0;
        for k in (0..self.chart.num_cols()).rev() {
            if !self.chart.column(k).is_empty() {
                position = k;
                break;
            }
        }

        RejectionInfo::from_items(position, &self.grammar, self.chart.column(position).iter())
    }

    /// Export a snapshot of the current chart state.
    ///
    /// Returns a vector where each element represents a chart column (position),
    /// containing all the Earley items at that position. This is useful for
    /// debugging and educational visualization of the parsing process.
    ///
    /// # Returns
    /// A vector of vectors, where `result[k]` contains all items in column `k`.
    #[must_use]
    #[allow(dead_code)]
    pub fn snapshot_chart(&self) -> Vec<Vec<Item>> {
        (0..self.chart.num_cols())
            .map(|k| self.chart.column(k).iter().copied().collect())
            .collect()
    }

    /// Export a pretty-printed snapshot of the current chart state.
    ///
    /// Returns a vector where each element represents a chart column (position),
    /// containing all the Earley items at that position formatted for human
    /// consumption. Items within each column are sorted deterministically.
    ///
    /// # Returns
    /// A vector of vectors, where `result[k]` contains all pretty items in column `k`.
    #[must_use]
    pub fn pretty_chart(&self) -> Vec<Vec<PrettyItem>> {
        self.chart.pretty_snapshot(&self.grammar)
    }

    /// Collect deterministic parse statistics for the completed run.
    #[must_use]
    pub(crate) fn stats(&self) -> ParseStats {
        let chart_columns = self.chart.num_cols();
        let mut max_column_len = 0;
        let mut total_items = 0;
        for k in 0..chart_columns {
            let len = self.chart.column(k).len();
            total_items += len;
            if len > max_column_len {
                max_column_len = len;
            }
        }

        ParseStats {
            chart_columns,
            max_column_len,
            total_items,
            completed_items: self.stats.completed,
            predicted_items: self.stats.predicted,
            scanned_items: self.stats.scanned,
            sppf_nodes: self.sppf.len(),
            sppf_edges: self.sppf.edge_count(),
            mode: ParseStatsMode::TokenStream,
        }
    }

    /// Check if the input was accepted by the grammar.
    #[must_use]
    #[allow(dead_code)]
    pub fn accepted(&self) -> bool {
        self.is_accepted()
    }

    /// Generate a Mermaid diagram representation of the SPPF parse tree.
    #[must_use]
    #[allow(dead_code)]
    pub fn mermaid(&self) -> String {
        // Find the root node of the parse tree
        self.sppf
            .root(Symbol::N(self.grammar.start), self.tokens.len())
            .map_or_else(
                || "graph TD\n    root[\"No valid parse tree\"]".to_string(),
                |root_id| {
                    // Create a ParseTree with the root node and default choices
                    let tree = super::sppf::ParseTree {
                        sppf: &self.sppf,
                        root: root_id,
                        choices: vec![],
                    };
                    tree.to_mermaid(self.grammar.as_ref())
                },
            )
    }

    /// Generate a pretty ASCII representation of the Earley chart.
    #[must_use]
    #[allow(dead_code)]
    pub fn chart_pretty(&self) -> String {
        format!("{:#?}", self.chart)
    }

    /// Get the captured events (only available when compiled with `--features events`).
    #[cfg(feature = "events")]
    #[must_use]
    #[allow(dead_code)]
    pub fn events(&self) -> &[Event<Tok>] {
        &self.events
    }

    /// Accept an Event and push it to the captured events list (if event capture is enabled).
    /// This becomes a no-op when the `events` feature is disabled.
    #[cfg(feature = "events")]
    #[inline]
    fn push_event_struct(&mut self, event: Event<Tok>) {
        if self.capture_events {
            self.events.push(event);
        }
    }

    /// Push an event to the captured events list (if event capture is enabled).
    /// This becomes a no-op when the `events` feature is disabled.
    #[cfg(feature = "events")]
    #[inline]
    fn push_event(&mut self, kind: StepKind, changes: Changes<Tok>) {
        if self.capture_events {
            let triggers = new_triggers!();
            self.events.push(Event {
                kind,
                changes,
                triggers,
            });
        }
    }

    /// No-op version of `push_event_struct` when events feature is disabled.
    #[cfg(not(feature = "events"))]
    #[inline]
    #[allow(clippy::missing_const_for_fn, clippy::needless_pass_by_value)]
    fn push_event_struct(&self, event: Event<Tok>) {
        let _ = self;
        let _ = event;
    }

    /// No-op version when events feature is disabled - gets optimized away.
    #[cfg(not(feature = "events"))]
    #[inline]
    #[allow(clippy::missing_const_for_fn)]
    fn push_event(&self, kind: StepKind, changes: Changes<Tok>) {
        let _ = self;
        let _ = kind;
        let _ = changes;
    }

    /// Consume the parser and extract owned artifacts.
    pub(crate) fn into_artifacts(self) -> EarleyArtifacts<Tok> {
        EarleyArtifacts {
            sppf: self.sppf,
            #[cfg(feature = "events")]
            events: self.events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::{GrammarBuilder, Symbol};
    use crate::test_util::Tok;

    #[test]
    fn recognize_without_sppf_does_not_build_forest() {
        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        builder.rule(s).rhs([Symbol::T(Tok::A)]);

        let grammar = match builder.build() {
            Ok(grammar) => Arc::new(grammar),
            Err(err) => panic!("failed to build test grammar: {err}"),
        };
        let tokens = [Tok::A];
        let mut earley = Earley::builder()
            .grammar(grammar)
            .tokens(&tokens)
            .use_sppf(false)
            .build();

        assert!(earley.recognize());
        assert_eq!(earley.sppf().len(), 0);
    }
}

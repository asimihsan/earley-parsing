// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step-by-step trace reconstruction from captured events.
//!
//! This module provides utilities to convert the raw events emitted by the
//! Earley driver into a human-readable step-by-step trace table, similar to
//! what you'd find in parsing textbooks.
//!
//! The module is feature-gated and only available when the `events` feature
//! is enabled, ensuring zero runtime cost when events are disabled.

use crate::TokenKind;
use crate::earley::item::Item;
use crate::event::{Change, Event, StepKind};
use crate::grammar::{Grammar, Symbol};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// A complete step-by-step trace of the Earley parsing process.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trace {
    /// Columns representing each input position (I0, I1, I2, ...).
    pub columns: Vec<TraceColumn>,
}

/// One column in the trace, representing all items at a specific input position.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceColumn {
    /// Column index (0 = I0, 1 = I1, etc.).
    pub index: usize,
    /// All entries (items) in this column.
    pub entries: Vec<TraceEntry>,
}

/// A single entry in the trace representing one Earley item and its derivation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceEntry {
    /// The Earley item formatted as text (e.g., "S → S • + E").
    pub item_text: String,
    /// Origin position of this item.
    pub position: usize,
    /// Human-readable reason for this item's creation.
    pub reason: String,
    /// Step number in the overall parsing process.
    pub step_number: usize,
    /// Step numbers that led to this step (for "from" references).
    pub from_steps: Vec<usize>,
}

/// Builds a trace from captured events and grammar.
pub struct TraceFormatter;

impl TraceFormatter {
    /// Convert a sequence of events into a structured trace.
    ///
    /// This analyzes each event's changes to reconstruct the step-by-step
    /// progression of the Earley algorithm, including proper step numbering
    /// and derivation tracking.
    ///
    /// # Parameters
    /// * `events` - The captured events from an Earley parse
    /// * `grammar` - The grammar used for parsing (needed for pretty-printing)
    ///
    /// # Returns
    /// A `Trace` structure that can be rendered as ASCII or serialized.
    ///
    /// # Panics
    /// Panics if events contain inconsistent data or if the grammar doesn't
    /// match the production indices referenced in the events.
    #[must_use]
    pub fn from_events<Tok: TokenKind>(events: &[Event<Tok>], grammar: &Grammar<Tok>) -> Trace {
        let mut builder = TraceBuilder::new(grammar);

        for event in events {
            builder.process_event(event);
        }

        builder.build()
    }
}

/// Internal builder for constructing traces from events.
struct TraceBuilder<'g, Tok> {
    grammar: &'g Grammar<Tok>,
    columns: Vec<TraceColumn>,
    step_counter: usize,
    // Track which items were inserted by which steps for "from" references
    item_to_step: crate::hasher::HashMap<(usize, Item), usize>,
}

impl<'g, Tok: TokenKind> TraceBuilder<'g, Tok> {
    fn new(grammar: &'g Grammar<Tok>) -> Self {
        Self {
            grammar,
            columns: Vec::new(),
            step_counter: 0,
            item_to_step: crate::hasher::HashMap::default(),
        }
    }

    fn process_event(&mut self, event: &Event<Tok>) {
        match event.kind {
            StepKind::Start => {
                // Process initial items from Start event
                self.process_action_event(event);
            }
            StepKind::Predict | StepKind::Scan | StepKind::Complete => {
                self.process_action_event(event);
            }
            StepKind::Done => {
                // Finalization, no new items
            }
        }
    }

    fn process_action_event(&mut self, event: &Event<Tok>) {
        // Process all ChartInsert changes in this event
        for change in &event.changes {
            if let Change::ChartInsert { col, item } = change {
                self.step_counter += 1;

                // Ensure we have enough columns
                while self.columns.len() <= *col {
                    self.columns.push(TraceColumn {
                        index: self.columns.len(),
                        entries: Vec::new(),
                    });
                }

                // Format the item without the origin position (we show that separately)
                let item_text = self.format_item_without_origin(item);

                // Determine the reason based on the event kind and the specific symbol
                let reason = self.format_reason(event.kind, item);

                // Map triggers to step numbers
                let from_steps: Vec<usize> = event
                    .triggers
                    .iter()
                    .filter_map(|tr| self.item_to_step.get(&(tr.col, tr.item)))
                    .copied()
                    .collect();

                // Create the trace entry
                let entry = TraceEntry {
                    item_text,
                    position: item.origin,
                    reason,
                    step_number: self.step_counter,
                    from_steps,
                };

                // Add to the appropriate column
                self.columns[*col].entries.push(entry);

                // Track this item for future "from" references
                self.item_to_step.insert((*col, *item), self.step_counter);
            }
        }
    }

    fn format_reason(&self, step_kind: StepKind, item: &Item) -> String {
        match step_kind {
            StepKind::Start => "initial item".to_string(),
            StepKind::Predict => {
                // For predict, we're predicting the LHS non-terminal
                let prod = &self.grammar.productions[item.prod];
                let nt_name = self.grammar.pretty_nt(prod.lhs);
                format!("predict {nt_name}")
            }
            StepKind::Scan => {
                // For scan, we consumed a terminal symbol
                let prod = &self.grammar.productions[item.prod];
                if item.dot > 0 {
                    // We just scanned the symbol at position dot-1
                    if let Some(Symbol::T(token)) = prod.rhs.get(item.dot - 1) {
                        format!("scan {token}")
                    } else {
                        "scan".to_string()
                    }
                } else {
                    "scan".to_string()
                }
            }
            StepKind::Complete => {
                // For complete, we completed a non-terminal
                let prod = &self.grammar.productions[item.prod];
                let nt_name = self.grammar.pretty_nt(prod.lhs);
                format!("complete {nt_name}")
            }
            StepKind::Done => "done".to_string(),
        }
    }

    fn format_item_without_origin(&self, item: &Item) -> String {
        let prod = &self.grammar.productions[item.prod];
        let lhs_name = self.grammar.pretty_nt(prod.lhs);

        // Build the RHS with dot insertion
        let mut rhs_parts = Vec::new();

        // Add symbols before the dot
        for (i, sym) in prod.rhs.iter().enumerate() {
            if i == item.dot {
                rhs_parts.push("•".to_string());
            }
            rhs_parts.push(self.grammar.pretty_sym(sym));
        }

        // If dot is at the end, add it after all symbols
        if item.dot == prod.rhs.len() {
            rhs_parts.push("•".to_string());
        }

        // Handle empty production case
        let rhs_text = if rhs_parts.is_empty() || (rhs_parts.len() == 1 && rhs_parts[0] == "•") {
            "• ε".to_string()
        } else {
            rhs_parts.join(" ")
        };

        format!("{lhs_name} → {rhs_text}")
    }

    fn build(self) -> Trace {
        Trace {
            columns: self.columns,
        }
    }
}

impl Trace {
    /// Render the trace as ASCII text in the standard tabular format.
    ///
    /// Produces output similar to:
    /// ```text
    /// Set   Item          Pos   Reason                 Step #
    /// I0
    ///       S' → . S      0     initial item           1
    ///       S → . S + E   0     predict S              2 (from 1)
    /// I1
    ///       E → ( . S )   0     scan (                 6 (from 5)
    /// ```
    #[must_use]
    pub fn to_ascii(&self) -> String {
        let mut output = String::new();

        // Header
        output.push_str("Set   Item          Pos   Reason                 Step #\n");

        for column in &self.columns {
            // Column header
            let _ = writeln!(output, "I{}", column.index);

            // Entries in this column
            for entry in &column.entries {
                let from_text = if entry.from_steps.is_empty() {
                    String::new()
                } else {
                    format!(
                        " (from {})",
                        entry
                            .from_steps
                            .iter()
                            .map(std::string::ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };

                let _ = writeln!(
                    output,
                    "      {:<12} {:<5} {:<20} {}{}",
                    entry.item_text, entry.position, entry.reason, entry.step_number, from_text
                );
            }
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earley::driver::Earley;
    use crate::grammar::{Grammar, Production};
    use crate::test_util::{Tok, init_tracing};
    use std::sync::Arc;

    fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    #[test]
    fn test_simple_trace_reconstruction() {
        init_tracing();

        // Simple grammar: S → 'A'
        // This is a minimal grammar where S (start symbol) directly produces terminal 'A'
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let g = Arc::new(Grammar::<Tok>::with_names(nt(0), prods, ["S"]));
        let tokens = [Tok::A];

        let mut p = Earley::builder()
            .grammar(g.clone())
            .tokens(&tokens)
            .capture_events(true)
            .build();

        assert!(p.recognize(), "Should accept 'a'");

        let events = p.events();
        let trace = TraceFormatter::from_events(events, &g);

        assert!(!trace.columns.is_empty(), "Trace should have columns");

        let ascii = trace.to_ascii();
        println!("Trace output:\n{ascii}");

        // Pedagogical assertions about the S → 'a' grammar:

        // This simple grammar has NO predict steps because the dot is immediately
        // before a terminal, not a non-terminal. Predict only applies when the
        // next symbol is a non-terminal.
        assert!(
            !ascii.contains("predict"),
            "S → 'a' grammar should have NO predict steps - only scan and initial"
        );

        // The grammar should have exactly 2 steps: initial item + scan
        // Count entries that have step numbers (contain non-header lines with items)
        let step_count = ascii
            .lines()
            .filter(|line| line.contains("→") && !line.contains("Set   Item"))
            .count();
        assert_eq!(step_count, 2, "Should have exactly 2 steps: initial + scan");

        // Should show initial item in column I0
        assert!(
            ascii.contains("initial item"),
            "Should show initial item step"
        );
        assert!(ascii.contains("I0"), "Should have column I0");

        // Should show scan step in column I1
        assert!(
            ascii.contains("scan a"),
            "Should show scan step for token a"
        );
        assert!(ascii.contains("I1"), "Should have column I1");

        // Should show step provenance: scan step came from initial step
        assert!(
            ascii.contains("(from 1)"),
            "Scan step should reference initial step"
        );

        // Snapshot the full trace output for regression testing
        insta::assert_snapshot!("simple_grammar_s_to_a", ascii);
    }

    #[test]
    fn test_ll1_grammar_trace_reconstruction() {
        init_tracing();

        // Arithmetic grammar with left recursion: S → S + E | E ; E → n | ( S )
        let prods = vec![
            // S → S + E
            Production::new(
                nt(0), // S
                [Symbol::N(nt(0)), Symbol::T(Tok::Plus), Symbol::N(nt(1))],
            ),
            // S → E
            Production::new(nt(0), [Symbol::N(nt(1))]),
            // E → n (Id)
            Production::new(nt(1), [Symbol::T(Tok::Id)]),
            // E → ( S )
            Production::new(
                nt(1),
                [
                    Symbol::T(Tok::LParen),
                    Symbol::N(nt(0)),
                    Symbol::T(Tok::RParen),
                ],
            ),
        ];
        let g = Arc::new(Grammar::<Tok>::with_names(nt(0), prods, ["S", "E"]));

        // Input: ( n ) + n
        // Tokenized as: [LParen, Id, RParen, Plus, Id]
        let tokens = [Tok::LParen, Tok::Id, Tok::RParen, Tok::Plus, Tok::Id];

        let mut p = Earley::builder()
            .grammar(g.clone())
            .tokens(&tokens)
            .capture_events(true)
            .build();

        assert!(p.recognize(), "Should accept '( n ) + n'");

        let events = p.events();
        let trace = TraceFormatter::from_events(events, &g);

        let ascii = trace.to_ascii();
        println!("LL1 Trace output:\n{ascii}");

        // Basic sanity checks
        assert!(ascii.contains("Set   Item"), "Should have header");
        assert!(ascii.contains("I0"), "Should have column I0");
        assert!(ascii.contains("initial item"), "Should have initial item");
        assert!(ascii.contains("predict"), "Should have predict steps");
        assert!(ascii.contains("scan"), "Should have scan steps");
        assert!(ascii.contains("complete"), "Should have complete steps");

        // Snapshot the full trace output for regression testing
        insta::assert_snapshot!("ll1_grammar_paren_n_plus_n", ascii);
    }
}

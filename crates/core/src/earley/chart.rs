// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Earley **chart** – an append-only collection of *columns* (a.k.a. Earley
//! sets).
//!
//! Each column `S(k)` stores [`Item`]s that are valid *after* reading the first
//! `k` tokens of the input.  The chart is therefore the central dynamic-
//! programming table that the Earley predictor / scanner / completer loop
//! operates on.
//!
//! Relationships:
//! • [`Item`](super::item) – the atomic state stored inside every column.
//! • [`GSS`](super::gss)  – charts do **not** know about stacks, but during
//!   *completion* the driver walks `GSS` edges to advance waiting items.
//! • [`SPPF`](super::sppf) – charts do **not** build parse trees; instead the
//!   driver attaches SPPF node indices to new items on insert.
//!
//! This file only defines the data structure and helper methods (insert, iterate
//! deduplicated, etc.).  The parse algorithm itself lives in
//! [`driver.rs`](super::driver).

/// ASCII table rendering for chart snapshots.
pub mod text;

use super::item::Item;
use crate::hasher::HashSet;
use serde::{Deserialize, Serialize};

/// Earley **column** – a single Earley set `S(k)` for input position `k`.
///
/// Internally every column owns two collections of [`Item`]s:
/// 1. `items`: a `HashSet` for **O(1) duplicate detection**.
/// 2. `queue`: a `Vec` that remembers **insertion order** so the driver can
///    pop unprocessed items deterministically without cloning the set.
///
/// The `head` index points at the next element in `queue` that has not yet
/// been popped by [`Column::pop_work`].  Once an item has been popped it is
/// never visited again – Earley items are immutable after insertion.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Column {
    items: HashSet<Item>,
    queue: Vec<Item>,
    head: usize,
}

impl Column {
    /// Create an empty column.
    #[must_use]
    pub fn new() -> Self {
        Self {
            items: HashSet::default(),
            queue: Vec::new(),
            head: 0,
        }
    }

    /// Attempt to insert `item`.
    ///
    /// Returns `true` **iff** the item was not already present in the column.
    /// In that case the item is also appended to the work-queue so that a
    /// subsequent [`pop_work`](Self::pop_work) call will eventually yield it.
    pub fn insert(&mut self, item: Item) -> bool {
        if self.items.insert(item) {
            self.queue.push(item);
            true
        } else {
            if let Some(existing) = self.items.get(&item) {
                debug_assert_eq!(
                    existing.sppf_id, item.sppf_id,
                    "duplicate item has mismatched sppf_id: existing={existing:?} new={item:?}"
                );
            }
            false
        }
    }

    /// Pop the **next unprocessed** item in FIFO insertion order.
    ///
    /// Returns `None` when every item currently in the column has already been
    /// popped.  Newly inserted items will be returned by future calls.
    pub fn pop_work(&mut self) -> Option<Item> {
        if self.head < self.queue.len() {
            let item = self.queue[self.head];
            self.head += 1;
            Some(item)
        } else {
            None
        }
    }

    /// Number of items currently stored (deduplicated).
    #[allow(dead_code)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Is the column empty?
    #[allow(dead_code)]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Return an iterator over **all** items in insertion order (deduplicated).
    ///
    /// This is used sparingly – the GSS usually avoids needing to iterate the
    /// entire column, but fallback code (when `use_gss == false`) still needs
    /// to inspect every item.
    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.items.iter()
    }
}

/// The full Earley **chart** – one [`Column`] per input position (0-based).
#[derive(Debug, Serialize, Deserialize)]
pub struct Chart {
    cols: Vec<Column>,
}

impl Chart {
    /// Create a chart sized for an input of length `input_len` tokens.
    ///
    /// This allocates **`input_len + 1`** columns because Earley indexing uses
    /// one extra set `S(0)` before any tokens are scanned.
    #[must_use]
    pub fn new(input_len: usize) -> Self {
        let mut cols = Vec::with_capacity(input_len + 1);
        for _ in 0..=input_len {
            cols.push(Column::new());
        }
        Self { cols }
    }

    /// Immutable access to column `k`.
    #[must_use]
    pub fn column(&self, k: usize) -> &Column {
        &self.cols[k]
    }

    /// Mutable access to column `k`.
    #[must_use]
    pub fn column_mut(&mut self, k: usize) -> &mut Column {
        &mut self.cols[k]
    }

    /// Insert `item` into column `k`.  Returns `true` if the item was new.
    pub fn insert(&mut self, k: usize, item: Item) -> bool {
        self.column_mut(k).insert(item)
    }

    /// Pop the next unprocessed item from column `k`.
    pub fn pop_work(&mut self, k: usize) -> Option<Item> {
        self.column_mut(k).pop_work()
    }

    /// Total number of columns in the chart.
    #[allow(dead_code)]
    #[must_use]
    pub const fn num_cols(&self) -> usize {
        self.cols.len()
    }

    /// Take a snapshot of the current chart state as pretty-printed items.
    ///
    /// Returns a vector where each element represents one column (Earley set)
    /// containing all items in that column formatted for human consumption.
    /// Items within each column are sorted first by origin, then by (prod, dot)
    /// for deterministic output.
    ///
    /// # Example
    /// ```rust,ignore
    /// # use earley_parsing_core::earley::{Chart, Item};
    /// # use earley_parsing_core::grammar::{Grammar, Production, Symbol};
    /// # use earley_parsing_core::test_util::{Tok, nt};
    /// let mut chart = Chart::new(1);
    /// let grammar = Grammar::new(nt(0), vec![
    ///     Production::new(nt(0), [Symbol::T(Tok::A)])
    /// ]);
    ///
    /// chart.insert(0, Item::seed(0, 0));
    /// let snapshot = chart.pretty_snapshot(&grammar);
    /// assert_eq!(snapshot.len(), 2); // columns 0 and 1
    /// assert_eq!(snapshot[0].len(), 1);
    /// assert_eq!(snapshot[0][0].text, "S0 → • a (0)");
    /// ```
    #[must_use]
    pub fn pretty_snapshot<T>(
        &self,
        grammar: &crate::grammar::Grammar<T>,
    ) -> Vec<Vec<super::item::PrettyItem>>
    where
        T: crate::TokenKind,
    {
        let mut result = Vec::with_capacity(self.cols.len());

        for column in &self.cols {
            // Collect all items from this column
            let mut items: Vec<Item> = column.items.iter().copied().collect();

            // Sort deterministically: first by origin, then by (prod, dot)
            items.sort_by_key(|item| (item.origin, item.prod, item.dot));

            // Convert to pretty items
            let pretty_items: Vec<super::item::PrettyItem> =
                items.into_iter().map(|item| item.pretty(grammar)).collect();

            result.push(pretty_items);
        }

        result
    }
}

// -----------------------------------------------------------------------------
// Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // Helper to create compact Item instances for tests.
    fn it(prod: usize, dot: usize, origin: usize) -> Item {
        Item {
            prod,
            dot,
            origin,
            sppf_id: None,
        }
    }

    fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    #[test]
    fn new_chart_has_expected_columns() {
        let chart = Chart::new(3);
        assert_eq!(chart.num_cols(), 4); // 0..=3
    }

    #[test]
    fn insert_and_dedup() {
        let mut chart = Chart::new(1);
        assert!(chart.insert(0, it(1, 0, 0)));
        assert!(!chart.insert(0, it(1, 0, 0))); // duplicate
        assert_eq!(chart.column(0).len(), 1);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "duplicate item has mismatched sppf_id")]
    fn insert_dedup_mismatched_sppf_id_panics_debug() {
        use crate::earley::sppf::SppfId;

        let mut chart = Chart::new(0);
        let base = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: Some(SppfId(1)),
        };
        let alt = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: Some(SppfId(2)),
        };

        assert!(chart.insert(0, base));
        let _ = chart.insert(0, alt);
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn insert_dedup_mismatched_sppf_id_release() {
        use crate::earley::sppf::SppfId;

        let mut chart = Chart::new(0);
        let base = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: Some(SppfId(1)),
        };
        let alt = Item {
            prod: 1,
            dot: 0,
            origin: 0,
            sppf_id: Some(SppfId(2)),
        };

        assert!(chart.insert(0, base));
        assert!(!chart.insert(0, alt)); // should dedup regardless of sppf_id
        assert_eq!(chart.column(0).len(), 1);
    }

    #[test]
    fn pop_fifo_order() {
        let mut chart = Chart::new(1);
        chart.insert(0, it(1, 0, 0));
        chart.insert(0, it(2, 0, 0));
        assert_eq!(chart.pop_work(0), Some(it(1, 0, 0)));
        assert_eq!(chart.pop_work(0), Some(it(2, 0, 0)));
        assert_eq!(chart.pop_work(0), None);
    }

    // ---------------- Property-based tests ----------------
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn dedup_property((prod, dot, origin) in (0usize..10, 0usize..10, 0usize..10)) {
            let mut chart = Chart::new(0);
            let item = it(prod, dot, origin);
            prop_assert!(chart.insert(0, item));
            prop_assert!(!chart.insert(0, item)); // second insert should dedup
            prop_assert_eq!(chart.column(0).len(), 1);
        }

        #[test]
        fn pop_contains_every_insert(items in proptest::collection::vec((0usize..5, 0usize..5, 0usize..5), 0..20)) {
            let mut chart = Chart::new(0);
            let mut expected = HashSet::default();
            for (prod, dot, origin) in &items {
                let item = it(*prod, *dot, *origin);
                chart.insert(0, item);
                expected.insert(item);
            }
            let mut seen = HashSet::default();
            while let Some(item) = chart.pop_work(0) {
                seen.insert(item);
            }
            prop_assert_eq!(seen, expected);
        }
    }

    #[test]
    fn pop_returns_all_inserted_items() {
        let mut column = Column::new();
        let items = [it(1, 0, 0), it(2, 1, 1), it(3, 2, 2)];

        for &item in &items {
            column.insert(item);
        }

        let mut popped = Vec::new();
        while let Some(item) = column.pop_work() {
            popped.push(item);
        }

        assert_eq!(popped.len(), items.len());
        for item in items {
            assert!(popped.contains(&item));
        }
    }

    #[test]
    fn pretty_snapshot_basic_functionality() {
        use crate::grammar::{Grammar, Production, Symbol};
        use crate::test_util::Tok;

        let mut chart = Chart::new(1);
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let grammar = Grammar::new(nt(0), prods);

        chart.insert(0, it(0, 0, 0));
        let snapshot = chart.pretty_snapshot(&grammar);

        assert_eq!(snapshot.len(), 2); // columns 0 and 1
        assert_eq!(snapshot[0].len(), 1);
        assert_eq!(snapshot[0][0].text, "S0 → • a (0)");
        assert_eq!(snapshot[1].len(), 0);
    }

    #[test]
    fn pretty_snapshot_deterministic_sorting() {
        use crate::grammar::{Grammar, Production, Symbol};
        use crate::test_util::Tok;

        let mut chart = Chart::new(2);
        let prods = vec![
            Production::new(nt(0), [Symbol::T(Tok::A)]),
            Production::new(nt(1), [Symbol::T(Tok::B)]),
        ];
        let grammar = Grammar::new(nt(0), prods);

        // Insert items in non-sorted order to test sorting
        chart.insert(0, it(1, 0, 1)); // higher production, higher origin
        chart.insert(0, it(0, 1, 0)); // lower production, lower origin
        chart.insert(0, it(0, 0, 1)); // lower production, higher origin
        chart.insert(0, it(1, 1, 0)); // higher production, lower origin

        let snapshot = chart.pretty_snapshot(&grammar);

        // Should be sorted by (origin, prod, dot)
        let items = &snapshot[0];
        assert_eq!(items.len(), 4);

        // Check that sorting is correct: origin first, then prod, then dot
        assert!(items[0].text.contains("(0)")); // origin 0
        assert!(items[1].text.contains("(0)")); // origin 0
        assert!(items[2].text.contains("(1)")); // origin 1
        assert!(items[3].text.contains("(1)")); // origin 1
    }

    #[test]
    fn pretty_snapshot_empty_columns() {
        use crate::grammar::{Grammar, Production, Symbol};
        use crate::test_util::Tok;

        let chart = Chart::new(2);
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let grammar = Grammar::new(nt(0), prods);

        let snapshot = chart.pretty_snapshot(&grammar);

        assert_eq!(snapshot.len(), 3); // columns 0, 1, 2
        assert_eq!(snapshot[0].len(), 0);
        assert_eq!(snapshot[1].len(), 0);
        assert_eq!(snapshot[2].len(), 0);
    }

    #[test]
    fn pretty_snapshot_multiple_columns() {
        use crate::grammar::{Grammar, Production, Symbol};
        use crate::test_util::Tok;

        let mut chart = Chart::new(2);
        let prods = vec![Production::new(
            nt(0),
            [Symbol::T(Tok::A), Symbol::T(Tok::B)],
        )];
        let grammar = Grammar::new(nt(0), prods);

        chart.insert(0, it(0, 0, 0)); // S0 → • A B (0)
        chart.insert(1, it(0, 1, 0)); // S0 → A • B (0)
        chart.insert(2, it(0, 2, 0)); // S0 → A B • (0)

        let snapshot = chart.pretty_snapshot(&grammar);

        assert_eq!(snapshot.len(), 3);
        assert_eq!(snapshot[0].len(), 1);
        assert_eq!(snapshot[1].len(), 1);
        assert_eq!(snapshot[2].len(), 1);

        assert!(snapshot[0][0].text.contains("→ • a b"));
        assert!(snapshot[1][0].text.contains("→ a • b"));
        assert!(snapshot[2][0].text.contains("→ a b •"));
    }
}

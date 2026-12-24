// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! ASCII table rendering for Earley chart snapshots.

use super::super::item::PrettyItem;

/// Render a chart snapshot as an ASCII table.
///
/// The table has columns representing input positions (0, 1, 2, ...) with
/// optional token lexemes shown below each position index. Each row contains
/// the pretty-printed items for that column, with ragged formatting handled
/// by padding spaces.
///
/// # Arguments
/// * `snapshot` - The pretty-printed chart data from `Chart::pretty_snapshot()`
/// * `tokens` - Optional token lexemes to display under position indices
///
/// # Example
/// ```rust,ignore
/// # use earley_parsing_core::earley::chart::text::to_table;
/// # use earley_parsing_core::earley::item::{PrettyItem, Phase};
/// let snapshot = vec![
///     vec![
///         PrettyItem { text: "Expr → • Term (0)".to_string(), phase: Phase::Predict },
///         PrettyItem { text: "Term → • Factor (0)".to_string(), phase: Phase::Predict },
///     ],
///     vec![
///         PrettyItem { text: "Term → Factor • (0)".to_string(), phase: Phase::Complete },
///     ],
/// ];
/// let tokens = Some(vec!["id".to_string()]);
/// let table = to_table(&snapshot, tokens.as_deref());
/// println!("{}", table);
/// ```
#[must_use]
#[allow(dead_code)]
pub fn to_table(snapshot: &[Vec<PrettyItem>], tokens: Option<&[String]>) -> String {
    if snapshot.is_empty() {
        return String::new();
    }

    let num_cols = snapshot.len();
    let mut result = Vec::new();

    // Header row with column indices
    let mut header = vec!["k".to_string()];
    for i in 0..num_cols {
        header.push(format!("{i}"));
    }
    result.push(header.join("   "));

    // Optional token row
    if let Some(token_strs) = tokens {
        let mut token_row = vec!["  ".to_string()]; // align with "k"
        for i in 0..num_cols {
            let token = token_strs.get(i).map_or("", std::string::String::as_str);
            token_row.push(token.to_string());
        }
        result.push(token_row.join("   "));
    }

    // Separator line
    let separator_len = header.join("   ").len().max(80);
    result.push("-".repeat(separator_len));

    // Find the maximum number of items in any column
    let max_items = snapshot.iter().map(std::vec::Vec::len).max().unwrap_or(0);

    // Data rows - each row represents one "slot" across all columns
    for row_idx in 0..max_items {
        let mut row_parts = Vec::new();

        // First column shows the row index or is empty
        if row_idx == 0 {
            row_parts.push(format!("{:<3}", "0"));
        } else {
            row_parts.push("   ".to_string());
        }

        // Add data for each column
        for col in snapshot.iter().take(num_cols) {
            let item_text = col.get(row_idx).map_or("", |item| item.text.as_str());

            // Pad to reasonable width for column alignment
            row_parts.push(format!("{item_text:<20}"));
        }

        let row_str = row_parts.join(" | ");
        // Only add non-empty rows (rows where at least one column has content)
        if snapshot.iter().any(|col| col.len() > row_idx) {
            result.push(row_str);
        }
    }

    result.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earley::item::Phase;

    #[test]
    fn empty_snapshot() {
        let snapshot: Vec<Vec<PrettyItem>> = vec![];
        let table = to_table(&snapshot, None);
        assert_eq!(table, "");
    }

    #[test]
    fn single_column_single_item() {
        let snapshot = vec![vec![PrettyItem {
            text: "S → • A (0)".to_string(),
            phase: Phase::Scan,
        }]];
        let table = to_table(&snapshot, None);
        assert!(table.contains("k   0"));
        assert!(table.contains("S → • A (0)"));
    }

    #[test]
    fn multiple_columns_with_tokens() {
        let snapshot = vec![
            vec![
                PrettyItem {
                    text: "Expr → • Term (0)".to_string(),
                    phase: Phase::Predict,
                },
                PrettyItem {
                    text: "Term → • id (0)".to_string(),
                    phase: Phase::Scan,
                },
            ],
            vec![
                PrettyItem {
                    text: "Term → id • (0)".to_string(),
                    phase: Phase::Complete,
                },
                PrettyItem {
                    text: "Expr → Term • (0)".to_string(),
                    phase: Phase::Complete,
                },
            ],
        ];
        let tokens = vec!["id".to_string()];
        let table = to_table(&snapshot, Some(&tokens));

        assert!(table.contains("k   0   1"));
        assert!(table.contains("    id"));
        assert!(table.contains("Expr → • Term (0)"));
        assert!(table.contains("Term → id • (0)"));
    }
}

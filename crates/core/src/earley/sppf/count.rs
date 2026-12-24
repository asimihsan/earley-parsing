// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Parse counting functionality for the SPPF.

use super::Sppf;
use super::node::{Node, PackedProd, SppfId};
use crate::TokenKind;

/// Number of parses represented by a given SPPF root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseCount {
    /// No derivations – the grammar does not derive the input.
    Zero,
    /// Exactly one derivation (unambiguous).
    One,
    /// Two or more derivations (ambiguous or infinitely many).
    Many,
}

impl ParseCount {
    /// Multiply two parse counts, saturating at Many.
    #[must_use]
    pub const fn saturating_mul(self, other: Self) -> Self {
        match (self, other) {
            (Self::Zero, _) | (_, Self::Zero) => Self::Zero,
            (Self::One, count) | (count, Self::One) => count,
            (Self::Many, Self::Many) => Self::Many,
        }
    }

    /// Add two parse counts, saturating at Many.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Zero, count) | (count, Self::Zero) => count,
            (Self::One, Self::One) | (_, Self::Many) | (Self::Many, _) => Self::Many,
        }
    }

    /// Check if this count is zero (no parses).
    #[must_use]
    pub const fn is_zero(self) -> bool {
        matches!(self, Self::Zero)
    }

    /// Check if this count is many (ambiguous).
    #[must_use]
    pub const fn is_many(self) -> bool {
        matches!(self, Self::Many)
    }
}

impl<T: TokenKind> Sppf<T> {
    /// Determine whether the parse is unambiguous, ambiguous or rejected by
    /// counting the number of derivations reachable from `root`.
    #[must_use]
    pub fn parse_count(&self, root: SppfId) -> ParseCount {
        let mut memo = vec![None; self.len()];
        let mut visiting = crate::hasher::HashSet::default();
        self.count_recursive(root, &mut memo, &mut visiting)
    }

    fn count_recursive(
        &self,
        id: SppfId,
        memo: &mut [Option<ParseCount>],
        visiting: &mut crate::hasher::HashSet<SppfId>,
    ) -> ParseCount {
        if let Some(count) = memo[id.0] {
            return count;
        }
        if !visiting.insert(id) {
            return ParseCount::Many; // Cycle detected (safe upper bound)
        }

        let family = match &self.arena[id.0] {
            Node::Symbol(sym) => {
                if sym.family.is_empty() {
                    // Terminal leaf or epsilon non-terminal.
                    visiting.remove(&id);
                    memo[id.0] = Some(ParseCount::One);
                    return ParseCount::One;
                }
                &sym.family
            }
            Node::Intermediate(inter) => &inter.family,
        };

        let mut total = ParseCount::Zero;
        for packed in family {
            let count = if matches!(packed.prod, PackedProd::TerminalLeaf) {
                ParseCount::One
            } else {
                let left_count = self.count_recursive(packed.left, memo, visiting);
                if left_count.is_zero() {
                    continue;
                }
                let right_count = self.count_recursive(packed.right, memo, visiting);
                left_count.saturating_mul(right_count)
            };
            total = total.saturating_add(count);
            if total.is_many() {
                break;
            }
        }

        visiting.remove(&id);
        memo[id.0] = Some(total);
        total
    }
}

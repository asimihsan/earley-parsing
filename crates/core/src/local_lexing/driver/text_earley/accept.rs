// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::TextEarley;
use crate::TokenKind;
use crate::local_lexing::TerminalLex;
use crate::parser::RejectionInfo;

impl<K, L, S> TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: crate::local_lexing::Selector<K>,
{
    pub(super) fn is_accepted(&self, end_pos: usize) -> bool {
        let Some(state) = self.columns.get(&end_pos) else {
            return false;
        };

        state.col.iter().any(|item| {
            let prod = &self.grammar.productions[item.prod];
            item.origin == self.start_pos
                && prod.lhs == self.grammar.start
                && item.dot == prod.rhs.len()
        })
    }

    pub(in super::super) fn farthest_accepted_position(&self) -> Option<usize> {
        self.columns
            .keys()
            .copied()
            .filter(|position| self.is_accepted(*position))
            .max()
    }

    pub(in super::super) fn rejection_info(&self) -> RejectionInfo<K> {
        let mut farthest = 0usize;
        for (&pos, state) in &self.columns {
            if !state.col.is_empty() && pos > farthest {
                farthest = pos;
            }
        }

        let items = self
            .columns
            .get(&farthest)
            .into_iter()
            .flat_map(|state| state.col.iter());
        RejectionInfo::from_items(farthest, &self.grammar, items)
    }
}

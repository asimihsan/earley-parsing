// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::{TerminalId, TextEarley, TextParseError};
use crate::TokenKind;
use crate::local_lexing::{Lexed, TerminalLex};
use std::sync::Arc;

impl<K, L, S> TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: crate::local_lexing::Selector<K>,
{
    pub(super) fn lex_ends_for_terminal(
        &mut self,
        terminal: TerminalId,
        start: usize,
        tmp: &mut Vec<Lexed<K>>,
    ) -> Result<Arc<[usize]>, TextParseError<K>> {
        if !self.input.is_char_boundary(start) {
            return Err(TextParseError::NonBoundaryStart { start });
        }

        let key = (terminal, start);
        if let Some(cached) = self.lex_cache.get(&key) {
            return Ok(Arc::clone(cached));
        }

        tmp.clear();
        let kind = &self.compiled.kinds_by_id[terminal.0 as usize];
        self.stats.lex_calls += 1;
        self.lexer.lex_at(kind, self.input, start, tmp);

        let mut ends: Vec<usize> = Vec::new();
        for cand in tmp.iter() {
            if &cand.kind != kind {
                return Err(TextParseError::WrongCandidateKind {
                    requested: *kind,
                    returned: cand.kind,
                });
            }

            if cand.end < start || (cand.end == start && !self.allow_epsilon()) {
                return Err(TextParseError::NonAdvancingToken {
                    kind: *kind,
                    start,
                    end: cand.end,
                });
            }

            if cand.end > self.input.len() {
                return Err(TextParseError::OutOfBoundsEnd {
                    kind: *kind,
                    end: cand.end,
                    input_len: self.input.len(),
                });
            }

            if !self.input.is_char_boundary(cand.end) {
                return Err(TextParseError::NonBoundaryEnd {
                    kind: *kind,
                    end: cand.end,
                });
            }

            ends.push(cand.end);
        }

        ends.sort_unstable();
        ends.dedup();
        let ends = Arc::from(ends.into_boxed_slice());
        self.lex_cache.insert(key, Arc::clone(&ends));
        Ok(ends)
    }
}

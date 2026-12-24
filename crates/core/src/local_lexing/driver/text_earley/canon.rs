// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::TextEarley;
use crate::TokenKind;
use crate::local_lexing::{Lexed, TerminalId, TerminalLex, TriviaMode};

type CandidateKey = (usize, u32, u32);

#[derive(Debug, Clone, Copy)]
struct BestTriviaCandidate {
    terminal: TerminalId,
    end: usize,
    key: CandidateKey,
}

impl<K, L, S> TextEarley<'_, K, L, S>
where
    K: TokenKind,
    L: TerminalLex<K>,
    S: crate::local_lexing::Selector<K>,
{
    pub(super) fn canon(
        &mut self,
        pos: usize,
    ) -> Result<usize, crate::local_lexing::TextParseError<K>> {
        use crate::local_lexing::TextParseError;

        if self.compiled.policy.trivia_mode != TriviaMode::Canonicalize {
            return Ok(pos);
        }
        if self.compiled.policy.trivia.is_empty() {
            return Ok(pos);
        }

        if pos == self.input.len() {
            return Ok(pos);
        }
        if !self.input.is_char_boundary(pos) {
            return Err(TextParseError::NonBoundaryStart { start: pos });
        }

        if let Some(&cached) = self.canon_cache.get(&pos) {
            return Ok(cached);
        }

        let mut tmp: Vec<Lexed<K>> = Vec::new();
        let mut visited: Vec<usize> = Vec::new();
        let mut k = pos;

        let trivia_to_consider = self.compiled.policy.trivia_to_consider.clone();

        loop {
            visited.push(k);

            let mut best: Option<BestTriviaCandidate> = None;
            for tid in trivia_to_consider.iter().copied() {
                let ends = self.lex_ends_for_terminal(tid, k, &mut tmp)?;
                let priority = self.compiled.selector_meta.priority_by_order[tid.0 as usize];

                for &end in ends.iter() {
                    if end == k {
                        continue;
                    }
                    let len = end.saturating_sub(k);
                    let key: CandidateKey = (len, priority, u32::MAX - tid.0);
                    match best {
                        None => {
                            best = Some(BestTriviaCandidate {
                                terminal: tid,
                                end,
                                key,
                            });
                        }
                        Some(prev) if key > prev.key => {
                            best = Some(BestTriviaCandidate {
                                terminal: tid,
                                end,
                                key,
                            });
                        }
                        _ => {}
                    }
                }
            }

            let Some(best) = best else {
                break;
            };

            if !self.compiled.policy.is_trivia[best.terminal.0 as usize] {
                break;
            }

            k = best.end;
            if k == self.input.len() {
                break;
            }

            if let Some(&cached) = self.canon_cache.get(&k) {
                k = cached;
                break;
            }
        }

        for v in visited {
            self.canon_cache.insert(v, k);
        }

        Ok(k)
    }
}

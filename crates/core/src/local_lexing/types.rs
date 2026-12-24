// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;

/// A token proposal produced by a per-terminal lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexed<K> {
    /// Terminal kind.
    pub kind: K,
    /// End byte position (exclusive) in the input string.
    pub end: usize,
}

/// Per-terminal lexer used by text-mode local-lexing parsing.
///
/// The driver calls `lex_at` for specific terminal kinds at specific start
/// positions. The lexer must push any matching candidates into `out`.
///
/// Current restrictions enforced by the driver:
/// - candidates must have `candidate.kind == *kind`
/// - in Strict mode, any admitted token must satisfy `end > start` (no ε / non-advancing tokens)
/// - in the recovery pass, ε tokens are allowed (`end == start`)
/// - `candidate.end` must be `<= input.len()` and a UTF-8 boundary
pub trait TerminalLex<K>
where
    K: TokenKind,
{
    /// Lex a candidate token of `kind` starting at byte position `start` in `input`.
    ///
    /// Implementations should push any matching candidates into `out`.
    ///
    /// # Contract
    /// The driver enforces:
    /// - Any emitted candidate must have `candidate.kind == *kind`.
    /// - In Strict mode, any admitted token must satisfy `end > start` (no ε / non-advancing tokens).
    /// - In the recovery pass, ε tokens are allowed (`end == start`).
    fn lex_at(&mut self, kind: &K, input: &str, start: usize, out: &mut Vec<Lexed<K>>);
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use thiserror::Error;

use crate::TokenKind;

use super::config::LexConfigError;

/// Kinds of deterministic limits enforced by text-mode local lexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextLimitKind {
    /// Cap on the number of sparse chart positions (columns) allocated.
    ActivePositions,
    /// Cap on the number of tokens admitted at a single start position.
    TokensPerPosition,
    /// Cap on the total number of tokens admitted across the entire parse.
    TokensTotal,
}

/// Text-mode parse errors for local lexing.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TextParseError<K>
where
    K: TokenKind,
{
    /// The provided [`LexConfig`](super::LexConfig) is invalid for the given grammar.
    #[error(transparent)]
    InvalidLexConfig(#[from] LexConfigError<K>),

    /// The lexer emitted a candidate whose `kind` does not match the requested terminal.
    #[error("lexer returned candidate kind {returned} when lexing terminal {requested}")]
    WrongCandidateKind {
        /// The terminal kind requested by the driver.
        requested: K,
        /// The terminal kind returned by the lexer.
        returned: K,
    },

    /// The lexer emitted a token that does not advance the input cursor (`end <= start`).
    #[error(
        "lexer produced non-advancing token for terminal {kind} at start {start} (end {end} <= start); Strict mode requires end > start"
    )]
    NonAdvancingToken {
        /// Terminal kind being lexed.
        kind: K,
        /// Start byte position of the lexing request.
        start: usize,
        /// End byte position returned by the lexer.
        end: usize,
    },

    /// The lexer emitted an end position that lies outside `input`.
    #[error(
        "lexer produced token end {end} outside input bounds (len {input_len}) for terminal {kind}"
    )]
    OutOfBoundsEnd {
        /// Terminal kind being lexed.
        kind: K,
        /// End byte position returned by the lexer.
        end: usize,
        /// Total input length in bytes.
        input_len: usize,
    },

    /// The lexer emitted an end position that is not a UTF-8 codepoint boundary.
    #[error("lexer produced non-UTF8-boundary end {end} for terminal {kind}")]
    NonBoundaryEnd {
        /// Terminal kind being lexed.
        kind: K,
        /// End byte position returned by the lexer.
        end: usize,
    },

    /// The driver attempted to lex at a start position that is not a UTF-8 codepoint boundary.
    #[error("driver encountered non-UTF8-boundary start {start}")]
    NonBoundaryStart {
        /// Start byte position that is not a UTF-8 boundary.
        start: usize,
    },

    /// The selector returned a terminal kind not present in the grammar.
    #[error("selector returned terminal not present in grammar: {kind}")]
    SelectorUnknownTerminal {
        /// Terminal kind produced by the selector.
        kind: K,
    },

    /// The selector returned a token that was not among the candidates at `start`.
    #[error("selector returned non-candidate token {kind} at start {start} with end {end}")]
    SelectorReturnedNonCandidate {
        /// Terminal kind produced by the selector.
        kind: K,
        /// Start byte position of the selection round.
        start: usize,
        /// End byte position returned by the selector.
        end: usize,
    },

    /// The parse run exceeded a configured deterministic safety limit.
    #[error(
        "text parse exceeded {limit:?} limit (observed {observed} > max {max}) at position {position:?}"
    )]
    LimitsExceeded {
        /// Which limit was exceeded.
        limit: TextLimitKind,
        /// Observed value that exceeded the limit.
        observed: usize,
        /// Configured maximum.
        max: usize,
        /// Optional position (byte offset) where the limit was triggered.
        position: Option<usize>,
    },
}

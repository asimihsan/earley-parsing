// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Token dump writer compatible with the upstream Pkl harness.
//!
//! Upstream Pkl token dumps record spans in **UTF-16 code units** (matching
//! Java/Kotlin `String` indexing), while Rust strings are indexed by UTF-8 byte
//! offsets. This module provides:
//! - a UTF-16 index mapping helper for `&str`,
//! - and a writer for the line-oriented `pkl-upstream-token-dump.v0` format.

use crate::FullToken;
use earley_parsing_core::Span;
use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

const TOKEN_DUMP_V0_HEADER: &str = "# pkl-upstream-token-dump.v0\n";
const TOKEN_DUMP_V0_FIELDS: &str = "# fields: idx\tkind\tstart_utf16\tend_utf16\tlen\tnewlines_between\tpreceded_by_semicolon\tlexeme_json\n";

/// Errors that can occur while mapping byte indices to UTF-16 indices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Utf16IndexError {
    /// The byte index is outside the input length.
    ByteIndexOutOfBounds {
        /// The requested byte index.
        byte_idx: usize,
        /// The input length in bytes.
        input_len: usize,
    },
    /// The byte index is not a UTF-8 character boundary.
    ByteIndexNotCharBoundary {
        /// The requested byte index.
        byte_idx: usize,
    },
}

impl fmt::Display for Utf16IndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ByteIndexOutOfBounds {
                byte_idx,
                input_len,
            } => {
                write!(
                    f,
                    "byte index {byte_idx} is out of bounds (len={input_len})"
                )
            }
            Self::ByteIndexNotCharBoundary { byte_idx } => {
                write!(f, "byte index {byte_idx} is not a UTF-8 character boundary")
            }
        }
    }
}

impl Error for Utf16IndexError {}

/// Precomputed mapping from UTF-8 byte indices to UTF-16 code unit indices.
///
/// The mapping is defined only for valid UTF-8 character boundaries (including
/// `0` and `input.len()`).
#[derive(Debug, Clone)]
pub struct Utf16IndexMap {
    input_len: usize,
    byte_to_utf16: Vec<(usize, usize)>,
}

impl Utf16IndexMap {
    /// Build a new index map for `input`.
    #[must_use]
    pub fn new(input: &str) -> Self {
        let mut byte_to_utf16 = Vec::with_capacity(input.chars().count().saturating_add(1));
        let mut utf16_idx = 0usize;

        byte_to_utf16.push((0, 0));
        for (byte_idx, ch) in input.char_indices() {
            if byte_idx != 0 {
                byte_to_utf16.push((byte_idx, utf16_idx));
            }
            utf16_idx = utf16_idx.saturating_add(ch.len_utf16());
        }

        let needs_end_entry = match byte_to_utf16.last() {
            Some((last_byte, _)) => *last_byte != input.len(),
            None => true,
        };
        if needs_end_entry {
            byte_to_utf16.push((input.len(), utf16_idx));
        }

        Self {
            input_len: input.len(),
            byte_to_utf16,
        }
    }

    /// Convert a UTF-8 byte index (character boundary) to a UTF-16 code unit
    /// index.
    ///
    /// # Errors
    /// Returns an error if:
    /// - `byte_idx` is out of bounds, or
    /// - `byte_idx` is not a UTF-8 character boundary.
    pub fn byte_to_utf16(&self, byte_idx: usize) -> Result<usize, Utf16IndexError> {
        if byte_idx > self.input_len {
            return Err(Utf16IndexError::ByteIndexOutOfBounds {
                byte_idx,
                input_len: self.input_len,
            });
        }

        self.byte_to_utf16
            .binary_search_by_key(&byte_idx, |(byte, _)| *byte)
            .map_or(
                Err(Utf16IndexError::ByteIndexNotCharBoundary { byte_idx }),
                |pos| Ok(self.byte_to_utf16[pos].1),
            )
    }

    /// Convert a byte-span to UTF-16 code unit indices.
    ///
    /// # Errors
    /// Returns an error if the span bounds are out of bounds or not UTF-8
    /// character boundaries.
    pub fn span_bytes_to_utf16(&self, span: Span) -> Result<(usize, usize), Utf16IndexError> {
        let start_utf16 = self.byte_to_utf16(span.start())?;
        let end_utf16 = self.byte_to_utf16(span.end())?;
        Ok((start_utf16, end_utf16))
    }
}

/// Errors that can occur while producing a v0 token dump.
#[derive(Debug)]
pub enum TokenDumpError {
    /// Span mapping error while converting byte indices to UTF-16.
    Utf16Index(Utf16IndexError),
    /// JSON escaping failure for `lexeme_json`.
    Json(serde_json::Error),
    /// Formatting failure while writing the dump text.
    Fmt(fmt::Error),
    /// The token span was not a valid UTF-8 slice for lexeme recovery.
    InvalidLexemeSpan {
        /// The token byte span.
        span: Span,
    },
}

impl fmt::Display for TokenDumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Utf16Index(err) => write!(f, "utf-16 index mapping failed: {err}"),
            Self::Json(err) => write!(f, "lexeme_json escaping failed: {err}"),
            Self::Fmt(_) => write!(f, "formatting failed"),
            Self::InvalidLexemeSpan { span } => write!(f, "token span {span} is not a valid slice"),
        }
    }
}

impl Error for TokenDumpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Utf16Index(err) => Some(err),
            Self::Json(err) => Some(err),
            Self::Fmt(err) => Some(err),
            Self::InvalidLexemeSpan { .. } => None,
        }
    }
}

impl From<Utf16IndexError> for TokenDumpError {
    fn from(value: Utf16IndexError) -> Self {
        Self::Utf16Index(value)
    }
}

impl From<serde_json::Error> for TokenDumpError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl From<fmt::Error> for TokenDumpError {
    fn from(value: fmt::Error) -> Self {
        Self::Fmt(value)
    }
}

/// Emit a token dump matching the upstream `pkl-upstream-token-dump.v0` format.
///
/// The `FullToken` list order is preserved.
///
/// # Errors
/// Returns an error if any token span is out of bounds or not aligned to UTF-8
/// character boundaries (required for UTF-16 indexing).
pub fn write_token_dump_v0(tokens: &[FullToken], input: &str) -> Result<String, TokenDumpError> {
    let mapper = Utf16IndexMap::new(input);
    let mut out = String::new();

    out.push_str(TOKEN_DUMP_V0_HEADER);
    out.push_str(TOKEN_DUMP_V0_FIELDS);

    for (idx, token) in tokens.iter().enumerate() {
        let (start_utf16, end_utf16) = mapper.span_bytes_to_utf16(token.span)?;
        let len = end_utf16 - start_utf16;
        let lexeme = token.lexeme.as_deref().map_or_else(
            || {
                input
                    .get(token.span.as_range())
                    .ok_or(TokenDumpError::InvalidLexemeSpan { span: token.span })
            },
            Ok,
        )?;
        let lexeme_json = serde_json::to_string(lexeme)?;

        writeln!(
            &mut out,
            "{idx}\t{}\t{start_utf16}\t{end_utf16}\t{len}\t{}\t{}\t{lexeme_json}",
            token.base_kind.text(),
            token.gap.newlines_between,
            token.gap.preceded_by_semicolon,
        )?;
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GapInfo;
    use crate::PklTok;

    #[test]
    fn utf16_map_ascii_is_identity() {
        let map = Utf16IndexMap::new("abc");
        assert_eq!(map.byte_to_utf16(0).ok(), Some(0));
        assert_eq!(map.byte_to_utf16(1).ok(), Some(1));
        assert_eq!(map.byte_to_utf16(2).ok(), Some(2));
        assert_eq!(map.byte_to_utf16(3).ok(), Some(3));
        assert!(matches!(
            map.byte_to_utf16(4),
            Err(Utf16IndexError::ByteIndexOutOfBounds { .. })
        ));
    }

    #[test]
    fn utf16_map_counts_surrogate_pairs() {
        let input = "a💣b";
        let map = Utf16IndexMap::new(input);

        assert_eq!(input.len(), 6);
        assert_eq!(map.byte_to_utf16(0).ok(), Some(0));
        assert_eq!(map.byte_to_utf16(1).ok(), Some(1));
        assert_eq!(map.byte_to_utf16(5).ok(), Some(3));
        assert_eq!(map.byte_to_utf16(6).ok(), Some(4));
        assert!(matches!(
            map.byte_to_utf16(2),
            Err(Utf16IndexError::ByteIndexNotCharBoundary { .. })
        ));
    }

    #[test]
    fn token_dump_v0_formats_expected_lines() {
        let input = "module x";
        let gap = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: false,
        };

        let tokens = vec![
            FullToken::new(PklTok::Module, Span::new(0, 6), "module", gap),
            FullToken::new(PklTok::Identifier, Span::new(7, 8), "x", gap),
            FullToken::new(PklTok::Eof, Span::new(8, 8), "", gap),
        ];

        let got = match write_token_dump_v0(&tokens, input) {
            Ok(text) => text,
            Err(err) => panic!("unexpected error: {err}"),
        };

        let expected = concat!(
            "# pkl-upstream-token-dump.v0\n",
            "# fields: idx\tkind\tstart_utf16\tend_utf16\tlen\tnewlines_between\tpreceded_by_semicolon\tlexeme_json\n",
            "0\tmodule\t0\t6\t6\t0\tfalse\t\"module\"\n",
            "1\tidentifier\t7\t8\t1\t0\tfalse\t\"x\"\n",
            "2\teof\t8\t8\t0\t0\tfalse\t\"\"\n",
        );

        assert_eq!(got, expected);
    }

    #[test]
    fn token_dump_v0_uses_utf16_for_unicode_spans() {
        let input = "💣";
        let gap = GapInfo::default();
        let tokens = vec![
            FullToken::new(PklTok::Identifier, Span::new(0, 4), "💣", gap),
            FullToken::new(PklTok::Eof, Span::new(4, 4), "", gap),
        ];

        let got = match write_token_dump_v0(&tokens, input) {
            Ok(text) => text,
            Err(err) => panic!("unexpected error: {err}"),
        };

        assert!(got.contains("0\tidentifier\t0\t2\t2\t0\tfalse\t\"💣\""));
        assert!(got.contains("1\teof\t2\t2\t0\t0\tfalse\t\"\""));
    }

    #[test]
    fn token_dump_v0_rejects_non_boundary_spans() {
        let input = "a💣b";
        let gap = GapInfo::default();
        let tokens = vec![FullToken::new(
            PklTok::Identifier,
            Span::new(2, 3),
            "x",
            gap,
        )];

        let Err(err) = write_token_dump_v0(&tokens, input) else {
            panic!("expected error, got Ok");
        };

        assert!(matches!(
            err,
            TokenDumpError::Utf16Index(Utf16IndexError::ByteIndexNotCharBoundary { .. })
        ));
    }
}

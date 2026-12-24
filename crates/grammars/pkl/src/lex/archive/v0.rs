// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v0 lexer for a non-string subset of Pkl.
//!
//! This lexer intentionally does **not** implement Pkl strings/interpolation.
//! It is used only for early parity tests against upstream `.tokens` fixtures.

use crate::lex::support;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;
use std::error::Error;
use std::fmt;

/// Errors that can occur while lexing with the v0 subset lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexV0Error {
    /// Encountered an unsupported byte in the input.
    UnexpectedByte {
        /// Byte offset where the error occurred.
        byte_idx: usize,
        /// The unexpected byte value.
        byte: u8,
    },
    /// Found an unterminated `/* ... */` block comment.
    UnterminatedBlockComment {
        /// Byte offset where the block comment started (`/` of `/*`).
        start: usize,
    },
    /// Found a token span that is not aligned to UTF-8 character boundaries.
    NonCharBoundarySpan {
        /// Byte offset where slicing would begin.
        start: usize,
        /// Byte offset where slicing would end.
        end: usize,
    },
}

impl fmt::Display for LexV0Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedByte { byte_idx, byte } => {
                write!(f, "unexpected byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedBlockComment { start } => {
                write!(f, "unterminated block comment starting at {start}")
            }
            Self::NonCharBoundarySpan { start, end } => {
                write!(f, "non-char-boundary span [{start},{end})")
            }
        }
    }
}

impl Error for LexV0Error {}

/// Lex a Pkl input into significant tokens + gap metadata for a non-string subset.
///
/// This is intended to mirror upstream "affix" behavior:
/// - line comments, block comments, and semicolons are treated as whitespace and
///   do not become tokens,
/// - `GapInfo` records newline counts and whether a semicolon was skipped before
///   the next significant token.
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments, or
/// - unsupported syntax for this v0 subset.
#[allow(clippy::too_many_lines)]
pub fn lex_v0_non_string(input: &str) -> Result<Vec<FullToken>, LexV0Error> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        support::skip_trivia_and_affixes(bytes, &mut pos, &mut gap, |start| {
            LexV0Error::UnterminatedBlockComment { start }
        })?;

        if pos >= bytes.len() {
            out.push(FullToken::new_without_lexeme(
                PklTok::Eof,
                Span::new(pos, pos),
                gap,
            ));
            return Ok(out);
        }

        let token_start = pos;
        let b = bytes[pos];

        let base_kind = match b {
            b'(' => {
                pos += 1;
                PklTok::LParen
            }
            b')' => {
                pos += 1;
                PklTok::RParen
            }
            b'[' => {
                pos += 1;
                PklTok::LBrack
            }
            b']' => {
                pos += 1;
                PklTok::RBrack
            }
            b'+' => {
                pos += 1;
                PklTok::Plus
            }
            b'-' => {
                pos += 1;
                PklTok::Minus
            }
            b'*' => {
                if support::starts_with(bytes, pos, b"**") {
                    pos += 2;
                    PklTok::Pow
                } else {
                    pos += 1;
                    PklTok::Star
                }
            }
            b'/' => {
                pos += 1;
                PklTok::Div
            }
            b'=' => {
                if support::starts_with(bytes, pos, b"==") {
                    pos += 2;
                    PklTok::Equal
                } else {
                    pos += 1;
                    PklTok::Assign
                }
            }
            b'<' => {
                if support::starts_with(bytes, pos, b"<=") {
                    pos += 2;
                    PklTok::Lte
                } else {
                    pos += 1;
                    PklTok::Lt
                }
            }
            b'>' => {
                if support::starts_with(bytes, pos, b">=") {
                    pos += 2;
                    PklTok::Gte
                } else {
                    pos += 1;
                    PklTok::Gt
                }
            }
            b'&' => {
                if support::starts_with(bytes, pos, b"&&") {
                    pos += 2;
                    PklTok::And
                } else {
                    return Err(LexV0Error::UnexpectedByte {
                        byte_idx: pos,
                        byte: b,
                    });
                }
            }
            b'|' => {
                if support::starts_with(bytes, pos, b"||") {
                    pos += 2;
                    PklTok::Or
                } else {
                    return Err(LexV0Error::UnexpectedByte {
                        byte_idx: pos,
                        byte: b,
                    });
                }
            }
            b'?' => {
                if support::starts_with(bytes, pos, b"?.") {
                    pos += 2;
                    PklTok::QDot
                } else if support::starts_with(bytes, pos, b"??") {
                    pos += 2;
                    PklTok::Coalesce
                } else {
                    pos += 1;
                    PklTok::Question
                }
            }
            b'!' => {
                if support::starts_with(bytes, pos, b"!!") {
                    pos += 2;
                    PklTok::NonNull
                } else if support::starts_with(bytes, pos, b"!=") {
                    pos += 2;
                    PklTok::NotEqual
                } else {
                    pos += 1;
                    PklTok::Not
                }
            }
            b'.' => {
                if pos + 1 < bytes.len() && bytes[pos + 1].is_ascii_digit() {
                    support::scan_dot_number(bytes, &mut pos);
                    PklTok::Float
                } else {
                    pos += 1;
                    PklTok::Dot
                }
            }
            b'0'..=b'9' => match support::scan_number(bytes, &mut pos) {
                support::NumberKind::Int => PklTok::Int,
                support::NumberKind::Float => PklTok::Float,
                support::NumberKind::Hex => PklTok::Hex,
                support::NumberKind::Bin => PklTok::Bin,
                support::NumberKind::Oct => PklTok::Oct,
            },
            _ if support::is_ident_start(b) => {
                lex_ident_or_keyword(bytes, &mut pos, input, token_start)?
            }
            _ => {
                return Err(LexV0Error::UnexpectedByte {
                    byte_idx: pos,
                    byte: b,
                });
            }
        };

        let token_end = pos;
        let _ = support::checked_slice(input, token_start, token_end, |start, end| {
            LexV0Error::NonCharBoundarySpan { start, end }
        })?;
        out.push(FullToken::new_without_lexeme(
            base_kind,
            Span::new(token_start, token_end),
            gap,
        ));
        gap = GapInfo::default();
    }
}

fn lex_ident_or_keyword(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV0Error> {
    support::scan_ident(bytes, pos);
    let ident = support::checked_slice(input, start, *pos, |start, end| {
        LexV0Error::NonCharBoundarySpan { start, end }
    })?;
    Ok(match ident {
        "module" => PklTok::Module,
        _ => PklTok::Identifier,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_comment_newlines_count_toward_gap() {
        let input = "a/*\n*/b";
        let tokens = lex_v0_non_string(input).unwrap_or_else(|err| panic!("{err}"));

        assert_eq!(tokens.len(), 3, "expected [a, b, eof]");
        assert_eq!(tokens[0].base_kind, PklTok::Identifier);
        assert_eq!(
            input.get(tokens[0].span.as_range()),
            Some("a"),
            "expected identifier span to cover 'a'"
        );
        assert_eq!(tokens[0].gap, GapInfo::default());

        assert_eq!(tokens[1].base_kind, PklTok::Identifier);
        assert_eq!(
            input.get(tokens[1].span.as_range()),
            Some("b"),
            "expected identifier span to cover 'b'"
        );
        assert_eq!(
            tokens[1].gap,
            GapInfo {
                newlines_between: 1,
                preceded_by_semicolon: false,
            }
        );

        assert_eq!(tokens[2].base_kind, PklTok::Eof);
    }
}

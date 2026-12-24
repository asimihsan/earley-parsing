// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v1 lexer for a small Pkl subset including basic `"..."` strings.
//!
//! This lexer intentionally does **not** implement:
//! - string escapes (handled in v2),
//! - interpolation, raw strings, or multiline strings.
//!
//! It exists to match the upstream token dump structure for `module_header.pkl`.

use crate::lex::support;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;
use std::error::Error;
use std::fmt;

/// Errors that can occur while lexing with the v1 subset lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexV1Error {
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
    /// Found a string literal missing its closing `"`.
    UnterminatedString {
        /// Byte offset where the string started (`"`).
        start: usize,
    },
    /// Strings containing escapes are out-of-scope for v1.
    UnsupportedStringEscape {
        /// Byte offset where the escape (`\\`) was encountered.
        byte_idx: usize,
    },
    /// Strings containing newlines are out-of-scope for v1.
    UnterminatedStringByNewline {
        /// Byte offset where the string started (`"`).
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

impl fmt::Display for LexV1Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedByte { byte_idx, byte } => {
                write!(f, "unexpected byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedBlockComment { start } => {
                write!(f, "unterminated block comment starting at {start}")
            }
            Self::UnterminatedString { start } => write!(f, "unterminated string at {start}"),
            Self::UnsupportedStringEscape { byte_idx } => {
                write!(f, "unsupported string escape at {byte_idx}")
            }
            Self::UnterminatedStringByNewline { start } => {
                write!(f, "string started at {start} contains a newline")
            }
            Self::NonCharBoundarySpan { start, end } => {
                write!(f, "non-char-boundary span [{start},{end})")
            }
        }
    }
}

impl Error for LexV1Error {}

/// Lex a Pkl input into significant tokens + gap metadata for a small subset.
///
/// This is a strict superset of the v0 non-string lexer:
/// - adds `.` as `dot`,
/// - adds keywords `import` and `amends`,
/// - adds basic `"..."` strings as `string_start`, `string_part`, `string_end`.
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments or strings,
/// - string escapes/newlines (out of scope for v1),
/// - unsupported syntax for this subset.
#[allow(clippy::too_many_lines)]
pub fn lex_v1_basic_strings(input: &str) -> Result<Vec<FullToken>, LexV1Error> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        support::skip_trivia_and_affixes(bytes, &mut pos, &mut gap, |start| {
            LexV1Error::UnterminatedBlockComment { start }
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

        if b == b'"' {
            lex_basic_string(input, bytes, &mut pos, &mut out, gap)?;
            gap = GapInfo::default();
            continue;
        }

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
                    return Err(LexV1Error::UnexpectedByte {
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
                    return Err(LexV1Error::UnexpectedByte {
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
                return Err(LexV1Error::UnexpectedByte {
                    byte_idx: pos,
                    byte: b,
                });
            }
        };

        let token_end = pos;
        let _ = support::checked_slice(input, token_start, token_end, |start, end| {
            LexV1Error::NonCharBoundarySpan { start, end }
        })?;
        out.push(FullToken::new_without_lexeme(
            base_kind,
            Span::new(token_start, token_end),
            gap,
        ));
        gap = GapInfo::default();
    }
}

fn lex_basic_string(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV1Error> {
    let start_quote = *pos;
    *pos += 1;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringStart,
        Span::new(start_quote, start_quote + 1),
        leading_gap,
    ));

    let content_start = *pos;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'"' => break,
            b'\\' => return Err(LexV1Error::UnsupportedStringEscape { byte_idx: *pos }),
            b'\n' | b'\r' => {
                return Err(LexV1Error::UnterminatedStringByNewline { start: start_quote });
            }
            _ => *pos += 1,
        }
    }

    if *pos >= bytes.len() {
        return Err(LexV1Error::UnterminatedString { start: start_quote });
    }

    let content_end = *pos;
    let end_quote = *pos;
    *pos += 1;

    let _ = support::checked_slice(input, content_start, content_end, |start, end| {
        LexV1Error::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        PklTok::StringPart,
        Span::new(content_start, content_end),
        GapInfo::default(),
    ));

    out.push(FullToken::new_without_lexeme(
        PklTok::StringEnd,
        Span::new(end_quote, end_quote + 1),
        GapInfo::default(),
    ));

    Ok(())
}

fn lex_ident_or_keyword(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV1Error> {
    support::scan_ident(bytes, pos);
    let ident = support::checked_slice(input, start, *pos, |start, end| {
        LexV1Error::NonCharBoundarySpan { start, end }
    })?;
    Ok(match ident {
        "module" => PklTok::Module,
        "import" => PklTok::Import,
        "amends" => PklTok::Amends,
        _ => PklTok::Identifier,
    })
}

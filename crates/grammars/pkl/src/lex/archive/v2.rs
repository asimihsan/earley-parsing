// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v2 lexer for a small Pkl subset including basic string escapes.
//!
//! This lexer intentionally does **not** implement:
//! - interpolation, raw strings, or multiline strings.
//!
//! It exists to match the upstream token dump structure for fixtures like:
//! - `module_header.pkl`
//! - `string_escapes.pkl`

use crate::lex::support;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;
use std::error::Error;
use std::fmt;

/// Errors that can occur while lexing with the v2 subset lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexV2Error {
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
    /// Strings containing newlines are out-of-scope for v2.
    UnterminatedStringByNewline {
        /// Byte offset where the string started (`"`).
        start: usize,
    },
    /// Encountered an unknown `\X` escape inside a string literal.
    InvalidStringEscape {
        /// Byte offset where the escape (`\\`) started.
        escape_start: usize,
        /// The byte immediately after the `\\` (if present).
        byte: u8,
    },
    /// Encountered a `\u{...}` escape with non-hex digits.
    InvalidUnicodeEscape {
        /// Byte offset of the first invalid character inside the `{...}` body.
        byte_idx: usize,
        /// The invalid byte.
        byte: u8,
    },
    /// Encountered a `\u{...` escape without a terminating `}`.
    UnterminatedUnicodeEscape {
        /// Byte offset where the escape (`\\`) started.
        escape_start: usize,
    },
    /// Found a token span that is not aligned to UTF-8 character boundaries.
    NonCharBoundarySpan {
        /// Byte offset where slicing would begin.
        start: usize,
        /// Byte offset where slicing would end.
        end: usize,
    },
}

impl fmt::Display for LexV2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedByte { byte_idx, byte } => {
                write!(f, "unexpected byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedBlockComment { start } => {
                write!(f, "unterminated block comment starting at {start}")
            }
            Self::UnterminatedString { start } => write!(f, "unterminated string at {start}"),
            Self::UnterminatedStringByNewline { start } => {
                write!(f, "string started at {start} contains a newline")
            }
            Self::InvalidStringEscape { escape_start, byte } => {
                write!(f, "invalid string escape \\0x{byte:02x} at {escape_start}")
            }
            Self::InvalidUnicodeEscape { byte_idx, byte } => {
                write!(f, "invalid unicode escape byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedUnicodeEscape { escape_start } => {
                write!(f, "unterminated unicode escape at {escape_start}")
            }
            Self::NonCharBoundarySpan { start, end } => {
                write!(f, "non-char-boundary span [{start},{end})")
            }
        }
    }
}

impl Error for LexV2Error {}

/// Lex a Pkl input into significant tokens + gap metadata for a small subset.
///
/// This is a strict superset of the v1 subset lexer:
/// - adds basic string escapes as `string_escape_*` tokens.
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments or strings,
/// - unsupported string constructs (newlines, unknown escapes),
/// - invalid unicode escape forms.
#[allow(clippy::too_many_lines)]
pub fn lex_v2_basic_string_escapes(input: &str) -> Result<Vec<FullToken>, LexV2Error> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        support::skip_trivia_and_affixes(bytes, &mut pos, &mut gap, |start| {
            LexV2Error::UnterminatedBlockComment { start }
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
            lex_string_with_escapes(input, bytes, &mut pos, &mut out, gap)?;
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
                    return Err(LexV2Error::UnexpectedByte {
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
                    return Err(LexV2Error::UnexpectedByte {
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
                return Err(LexV2Error::UnexpectedByte {
                    byte_idx: pos,
                    byte: b,
                });
            }
        };

        let token_end = pos;
        let _ = support::checked_slice(input, token_start, token_end, |start, end| {
            LexV2Error::NonCharBoundarySpan { start, end }
        })?;
        out.push(FullToken::new_without_lexeme(
            base_kind,
            Span::new(token_start, token_end),
            gap,
        ));
        gap = GapInfo::default();
    }
}

fn lex_string_with_escapes(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV2Error> {
    let start_quote = *pos;
    *pos += 1;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringStart,
        Span::new(start_quote, start_quote + 1),
        leading_gap,
    ));

    let mut segment_start = *pos;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'"' => break,
            b'\n' | b'\r' => {
                return Err(LexV2Error::UnterminatedStringByNewline { start: start_quote });
            }
            b'\\' => {
                let escape_start = *pos;

                push_string_part(input, out, segment_start, escape_start)?;

                *pos += 1;
                if *pos >= bytes.len() {
                    return Err(LexV2Error::UnterminatedString { start: start_quote });
                }

                let kind = match bytes[*pos] {
                    b'n' => {
                        *pos += 1;
                        PklTok::StringEscapeNewline
                    }
                    b't' => {
                        *pos += 1;
                        PklTok::StringEscapeTab
                    }
                    b'r' => {
                        *pos += 1;
                        PklTok::StringEscapeReturn
                    }
                    b'"' => {
                        *pos += 1;
                        PklTok::StringEscapeQuote
                    }
                    b'\\' => {
                        *pos += 1;
                        PklTok::StringEscapeBackslash
                    }
                    b'u' => {
                        *pos += 1;
                        lex_unicode_escape(bytes, pos, escape_start)?
                    }
                    other => {
                        return Err(LexV2Error::InvalidStringEscape {
                            escape_start,
                            byte: other,
                        });
                    }
                };

                let escape_end = *pos;
                let _ = support::checked_slice(input, escape_start, escape_end, |start, end| {
                    LexV2Error::NonCharBoundarySpan { start, end }
                })?;

                out.push(FullToken::new_without_lexeme(
                    kind,
                    Span::new(escape_start, escape_end),
                    GapInfo::default(),
                ));

                segment_start = *pos;
            }
            _ => *pos += 1,
        }
    }

    if *pos >= bytes.len() {
        return Err(LexV2Error::UnterminatedString { start: start_quote });
    }

    let content_end = *pos;
    push_string_part(input, out, segment_start, content_end)?;

    let end_quote = *pos;
    *pos += 1;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringEnd,
        Span::new(end_quote, end_quote + 1),
        GapInfo::default(),
    ));

    Ok(())
}

fn push_string_part(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
) -> Result<(), LexV2Error> {
    let _ = support::checked_slice(input, start, end, |start, end| {
        LexV2Error::NonCharBoundarySpan { start, end }
    })?;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringPart,
        Span::new(start, end),
        GapInfo::default(),
    ));
    Ok(())
}

fn lex_unicode_escape(
    bytes: &[u8],
    pos: &mut usize,
    escape_start: usize,
) -> Result<PklTok, LexV2Error> {
    if *pos >= bytes.len() || bytes[*pos] != b'{' {
        let byte = bytes.get(*pos).copied().unwrap_or_default();
        return Err(LexV2Error::InvalidStringEscape { escape_start, byte });
    }
    *pos += 1;

    let mut digits = 0usize;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'}' => {
                *pos += 1;
                if digits == 0 {
                    return Err(LexV2Error::InvalidUnicodeEscape {
                        byte_idx: *pos - 1,
                        byte: b'}',
                    });
                }
                return Ok(PklTok::StringEscapeUnicode);
            }
            b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => {
                digits += 1;
                *pos += 1;
            }
            other => {
                return Err(LexV2Error::InvalidUnicodeEscape {
                    byte_idx: *pos,
                    byte: other,
                });
            }
        }
    }

    Err(LexV2Error::UnterminatedUnicodeEscape { escape_start })
}

fn lex_ident_or_keyword(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV2Error> {
    support::scan_ident(bytes, pos);
    let ident = support::checked_slice(input, start, *pos, |start, end| {
        LexV2Error::NonCharBoundarySpan { start, end }
    })?;
    Ok(match ident {
        "module" => PklTok::Module,
        "import" => PklTok::Import,
        "amends" => PklTok::Amends,
        _ => PklTok::Identifier,
    })
}

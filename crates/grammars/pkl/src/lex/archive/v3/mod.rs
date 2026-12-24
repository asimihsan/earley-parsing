// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v3 lexer for a small Pkl subset including multiline strings.
//!
//! This lexer intentionally does **not** implement:
//! - interpolation or raw strings (`#"... "#`),
//! - multiline indentation stripping (parser-enforced semantics).
//!
//! It exists to match the upstream token dump structure for fixtures like:
//! - `string_multiline.pkl`

mod error;

pub use error::LexV3Error;

use crate::lex::support;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;

/// Lex a Pkl input into significant tokens + gap metadata for a small subset.
///
/// This is a strict superset of the v2 subset lexer:
/// - adds triple-quoted multiline strings (`"""..."""`) as:
///   - `string_multi_start`
///   - `string_newline`
///   - `string_part` / `string_escape_*`
///   - `string_end`
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments or strings,
/// - unsupported syntax for this subset.
#[allow(clippy::too_many_lines)]
pub fn lex_v3_multiline_strings(input: &str) -> Result<Vec<FullToken>, LexV3Error> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        support::skip_trivia_and_affixes(bytes, &mut pos, &mut gap, |start| {
            LexV3Error::UnterminatedBlockComment { start }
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
            if support::starts_with(bytes, pos, b"\"\"\"") {
                lex_multiline_string_with_escapes(input, bytes, &mut pos, &mut out, gap)?;
            } else {
                lex_string_with_escapes(input, bytes, &mut pos, &mut out, gap)?;
            }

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
            b',' => {
                pos += 1;
                PklTok::Comma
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
            b'~' => {
                if support::starts_with(bytes, pos, b"~/") {
                    pos += 2;
                    PklTok::IntDiv
                } else {
                    return Err(LexV3Error::UnexpectedByte {
                        byte_idx: pos,
                        byte: b,
                    });
                }
            }
            b'%' => {
                pos += 1;
                PklTok::Mod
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
                    return Err(LexV3Error::UnexpectedByte {
                        byte_idx: pos,
                        byte: b,
                    });
                }
            }
            b'|' => {
                if support::starts_with(bytes, pos, b"||") {
                    pos += 2;
                    PklTok::Or
                } else if support::starts_with(bytes, pos, b"|>") {
                    pos += 2;
                    PklTok::Pipe
                } else {
                    pos += 1;
                    PklTok::Union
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
                return Err(LexV3Error::UnexpectedByte {
                    byte_idx: pos,
                    byte: b,
                });
            }
        };

        let token_end = pos;
        let _ = support::checked_slice(input, token_start, token_end, |start, end| {
            LexV3Error::NonCharBoundarySpan { start, end }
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
) -> Result<(), LexV3Error> {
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
                return Err(LexV3Error::UnterminatedStringByNewline { start: start_quote });
            }
            b'\\' => {
                let escape_start = *pos;
                push_string_part(input, out, segment_start, escape_start)?;

                *pos += 1;
                if *pos >= bytes.len() {
                    return Err(LexV3Error::UnterminatedString { start: start_quote });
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
                        return Err(LexV3Error::InvalidStringEscape {
                            escape_start,
                            byte: other,
                        });
                    }
                };

                let escape_end = *pos;
                let _ = support::checked_slice(input, escape_start, escape_end, |start, end| {
                    LexV3Error::NonCharBoundarySpan { start, end }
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
        return Err(LexV3Error::UnterminatedString { start: start_quote });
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

fn lex_multiline_string_with_escapes(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV3Error> {
    let start_delim = *pos;
    *pos += 3;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringMultiStart,
        Span::new(start_delim, start_delim + 3),
        leading_gap,
    ));

    let mut segment_start = *pos;
    while *pos < bytes.len() {
        if support::starts_with(bytes, *pos, b"\"\"\"") {
            break;
        }

        match bytes[*pos] {
            b'\n' | b'\r' => {
                let newline_start = *pos;
                if segment_start != newline_start {
                    push_string_part(input, out, segment_start, newline_start)?;
                }

                support::consume_newline(bytes, pos);
                let newline_end = *pos;

                let _ = support::checked_slice(input, newline_start, newline_end, |start, end| {
                    LexV3Error::NonCharBoundarySpan { start, end }
                })?;
                out.push(FullToken::new_without_lexeme(
                    PklTok::StringNewline,
                    Span::new(newline_start, newline_end),
                    GapInfo::default(),
                ));

                segment_start = *pos;
            }
            b'\\' => {
                let escape_start = *pos;
                push_string_part(input, out, segment_start, escape_start)?;

                *pos += 1;
                if *pos >= bytes.len() {
                    return Err(LexV3Error::UnterminatedString { start: start_delim });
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
                        return Err(LexV3Error::InvalidStringEscape {
                            escape_start,
                            byte: other,
                        });
                    }
                };

                let escape_end = *pos;
                let _ = support::checked_slice(input, escape_start, escape_end, |start, end| {
                    LexV3Error::NonCharBoundarySpan { start, end }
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
        return Err(LexV3Error::UnterminatedString { start: start_delim });
    }

    let content_end = *pos;
    push_string_part(input, out, segment_start, content_end)?;

    let end_delim = *pos;
    *pos += 3;
    out.push(FullToken::new_without_lexeme(
        PklTok::StringEnd,
        Span::new(end_delim, end_delim + 3),
        GapInfo::default(),
    ));

    Ok(())
}

fn push_string_part(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
) -> Result<(), LexV3Error> {
    let _ = support::checked_slice(input, start, end, |start, end| {
        LexV3Error::NonCharBoundarySpan { start, end }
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
) -> Result<PklTok, LexV3Error> {
    if *pos >= bytes.len() || bytes[*pos] != b'{' {
        let byte = bytes.get(*pos).copied().unwrap_or_default();
        return Err(LexV3Error::InvalidStringEscape { escape_start, byte });
    }
    *pos += 1;

    let mut digits = 0usize;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'}' => {
                *pos += 1;
                if digits == 0 {
                    return Err(LexV3Error::InvalidUnicodeEscape {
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
                return Err(LexV3Error::InvalidUnicodeEscape {
                    byte_idx: *pos,
                    byte: other,
                });
            }
        }
    }

    Err(LexV3Error::UnterminatedUnicodeEscape { escape_start })
}

fn lex_ident_or_keyword(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV3Error> {
    support::scan_ident(bytes, pos);
    let ident = support::checked_slice(input, start, *pos, |start, end| {
        LexV3Error::NonCharBoundarySpan { start, end }
    })?;

    Ok(match ident {
        "module" => PklTok::Module,
        "this" => PklTok::This,
        "outer" => PklTok::Outer,
        "import" => PklTok::Import,
        "amends" => PklTok::Amends,
        "as" => PklTok::As,
        "is" => PklTok::Is,
        "true" => PklTok::True,
        "false" => PklTok::False,
        "null" => PklTok::Null,
        _ => PklTok::Identifier,
    })
}

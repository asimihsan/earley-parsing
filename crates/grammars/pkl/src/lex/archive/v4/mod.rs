// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v4 lexer for a small Pkl subset including raw strings.
//!
//! This lexer intentionally does **not** implement:
//! - interpolation (`\(` / `\#*(`).
//!
//! It exists to match the upstream token dump structure for fixtures like:
//! - `string_raw_delimiters.pkl`

mod error;
mod strings;

pub use error::LexV4Error;

use crate::lex::support;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;

/// Lex a Pkl input into significant tokens + gap metadata for a small subset.
///
/// This is a strict superset of the v3 subset lexer:
/// - adds pound-delimited raw strings (`#"... "#`, `##"... "##`, ...).
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments or strings,
/// - unsupported syntax for this subset.
pub fn lex_v4_raw_strings(input: &str) -> Result<Vec<FullToken>, LexV4Error> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        support::skip_trivia_and_affixes(bytes, &mut pos, &mut gap, |start| {
            LexV4Error::UnterminatedBlockComment { start }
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

        if b == b'#'
            && let Some(pounds) = scan_raw_string_pounds(bytes, pos)
        {
            lex_raw_string(input, bytes, &mut pos, &mut out, gap, pounds)?;
            gap = GapInfo::default();
            continue;
        }

        if b == b'"' {
            if support::starts_with(bytes, pos, b"\"\"\"") {
                strings::lex_multiline_string_with_escapes(input, bytes, &mut pos, &mut out, gap)?;
            } else {
                strings::lex_string_with_escapes(input, bytes, &mut pos, &mut out, gap)?;
            }

            gap = GapInfo::default();
            continue;
        }

        let base_kind = lex_non_string_token(bytes, &mut pos, input, token_start)?;
        push_token(input, &mut out, token_start, pos, base_kind, gap)?;
        gap = GapInfo::default();
    }
}

fn push_token(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
    kind: PklTok,
    gap: GapInfo,
) -> Result<(), LexV4Error> {
    let _ = support::checked_slice(input, start, end, |start, end| {
        LexV4Error::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        kind,
        Span::new(start, end),
        gap,
    ));
    Ok(())
}

#[allow(clippy::too_many_lines)]
fn lex_non_string_token(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV4Error> {
    let b = bytes[*pos];
    Ok(match b {
        b'(' => {
            *pos += 1;
            PklTok::LParen
        }
        b')' => {
            *pos += 1;
            PklTok::RParen
        }
        b'[' => {
            *pos += 1;
            PklTok::LBrack
        }
        b']' => {
            *pos += 1;
            PklTok::RBrack
        }
        b'+' => {
            *pos += 1;
            PklTok::Plus
        }
        b'-' => {
            *pos += 1;
            PklTok::Minus
        }
        b'*' => {
            if support::starts_with(bytes, *pos, b"**") {
                *pos += 2;
                PklTok::Pow
            } else {
                *pos += 1;
                PklTok::Star
            }
        }
        b'/' => {
            *pos += 1;
            PklTok::Div
        }
        b'=' => {
            if support::starts_with(bytes, *pos, b"==") {
                *pos += 2;
                PklTok::Equal
            } else {
                *pos += 1;
                PklTok::Assign
            }
        }
        b'<' => {
            if support::starts_with(bytes, *pos, b"<=") {
                *pos += 2;
                PklTok::Lte
            } else {
                *pos += 1;
                PklTok::Lt
            }
        }
        b'>' => {
            if support::starts_with(bytes, *pos, b">=") {
                *pos += 2;
                PklTok::Gte
            } else {
                *pos += 1;
                PklTok::Gt
            }
        }
        b'&' => {
            if support::starts_with(bytes, *pos, b"&&") {
                *pos += 2;
                PklTok::And
            } else {
                return Err(LexV4Error::UnexpectedByte {
                    byte_idx: *pos,
                    byte: b,
                });
            }
        }
        b'|' => {
            if support::starts_with(bytes, *pos, b"||") {
                *pos += 2;
                PklTok::Or
            } else {
                return Err(LexV4Error::UnexpectedByte {
                    byte_idx: *pos,
                    byte: b,
                });
            }
        }
        b'?' => {
            if support::starts_with(bytes, *pos, b"?.") {
                *pos += 2;
                PklTok::QDot
            } else if support::starts_with(bytes, *pos, b"??") {
                *pos += 2;
                PklTok::Coalesce
            } else {
                *pos += 1;
                PklTok::Question
            }
        }
        b'!' => {
            if support::starts_with(bytes, *pos, b"!!") {
                *pos += 2;
                PklTok::NonNull
            } else if support::starts_with(bytes, *pos, b"!=") {
                *pos += 2;
                PklTok::NotEqual
            } else {
                *pos += 1;
                PklTok::Not
            }
        }
        b'.' => {
            if *pos + 1 < bytes.len() && bytes[*pos + 1].is_ascii_digit() {
                support::scan_dot_number(bytes, pos);
                PklTok::Float
            } else {
                *pos += 1;
                PklTok::Dot
            }
        }
        b'0'..=b'9' => match support::scan_number(bytes, pos) {
            support::NumberKind::Int => PklTok::Int,
            support::NumberKind::Float => PklTok::Float,
            support::NumberKind::Hex => PklTok::Hex,
            support::NumberKind::Bin => PklTok::Bin,
            support::NumberKind::Oct => PklTok::Oct,
        },
        _ if support::is_ident_start(b) => lex_ident_or_keyword(bytes, pos, input, start)?,
        _ => {
            return Err(LexV4Error::UnexpectedByte {
                byte_idx: *pos,
                byte: b,
            });
        }
    })
}

const fn scan_raw_string_pounds(bytes: &[u8], start: usize) -> Option<usize> {
    let mut pos = start;
    let mut pounds = 0usize;

    while pos < bytes.len() && bytes[pos] == b'#' {
        pounds += 1;
        pos += 1;
    }

    if pounds == 0 || pos >= bytes.len() || bytes[pos] != b'"' {
        return None;
    }

    Some(pounds)
}

fn lex_raw_string(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
    pounds: usize,
) -> Result<(), LexV4Error> {
    let start_delim = *pos;
    *pos += pounds;

    let quote = *pos;
    *pos += 1;

    let _ = support::checked_slice(input, start_delim, *pos, |start, end| {
        LexV4Error::NonCharBoundarySpan { start, end }
    })?;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringStart,
        Span::new(start_delim, *pos),
        leading_gap,
    ));

    let segment_start = *pos;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'\n' | b'\r' => return Err(LexV4Error::UnterminatedStringByNewline { start: quote }),
            b'"' if is_raw_string_end(bytes, *pos, pounds) => break,
            _ => *pos += 1,
        }
    }

    if *pos >= bytes.len() {
        return Err(LexV4Error::UnterminatedString { start: quote });
    }

    let content_end = *pos;
    strings::push_string_part(input, out, segment_start, content_end)?;

    let end_delim = *pos;
    *pos += 1 + pounds;

    let _ = support::checked_slice(input, end_delim, *pos, |start, end| {
        LexV4Error::NonCharBoundarySpan { start, end }
    })?;

    out.push(FullToken::new_without_lexeme(
        PklTok::StringEnd,
        Span::new(end_delim, *pos),
        GapInfo::default(),
    ));

    Ok(())
}

fn is_raw_string_end(bytes: &[u8], quote_pos: usize, pounds: usize) -> bool {
    if pounds == 0 {
        return false;
    }

    let end = quote_pos.saturating_add(1).saturating_add(pounds);
    if end > bytes.len() {
        return false;
    }

    bytes[quote_pos + 1..end].iter().all(|b| *b == b'#')
}

fn lex_ident_or_keyword(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV4Error> {
    support::scan_ident(bytes, pos);
    let ident = support::checked_slice(input, start, *pos, |start, end| {
        LexV4Error::NonCharBoundarySpan { start, end }
    })?;

    Ok(match ident {
        "module" => PklTok::Module,
        "import" => PklTok::Import,
        "amends" => PklTok::Amends,
        _ => PklTok::Identifier,
    })
}

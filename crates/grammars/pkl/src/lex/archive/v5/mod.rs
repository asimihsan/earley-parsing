// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v5 lexer for a small Pkl subset including string interpolation.
//!
//! This lexer supports:
//! - normal strings (`"..."`) with escapes and interpolation start `\(`,
//! - multiline strings (`"""..."""`) with escapes and interpolation start `\(`,
//! - raw strings (`#"... "#`, `##"... "##`, ...) with interpolation start `\#*(`.
//!
//! This is intentionally still a *subset* lexer; it is built to match the token
//! dump structure for curated fixtures like:
//! - `string_interpolation.pkl`

mod error;
mod strings;

pub use error::LexV5Error;

use crate::lex::support;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;

/// Lex a Pkl input into significant tokens + gap metadata for a small subset.
///
/// This extends v4 with interpolation:
/// - `\(` in normal strings
/// - `\#*(` in raw strings, where the `#` count matches the raw delimiter count.
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments or strings,
/// - unterminated interpolations,
/// - unsupported syntax for this subset.
pub fn lex_v5_string_interpolation(input: &str) -> Result<Vec<FullToken>, LexV5Error> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        support::skip_trivia_and_affixes(bytes, &mut pos, &mut gap, |start| {
            LexV5Error::UnterminatedBlockComment { start }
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
            strings::lex_raw_string_with_interpolation(
                input, bytes, &mut pos, &mut out, gap, pounds,
            )?;
            gap = GapInfo::default();
            continue;
        }

        if b == b'"' {
            if support::starts_with(bytes, pos, b"\"\"\"") {
                strings::lex_multiline_string_with_interpolation(
                    input, bytes, &mut pos, &mut out, gap,
                )?;
            } else {
                strings::lex_string_with_interpolation(input, bytes, &mut pos, &mut out, gap)?;
            }

            gap = GapInfo::default();
            continue;
        }

        let base_kind = lex_non_string_token(bytes, &mut pos, input, token_start)?;
        push_token(input, &mut out, token_start, pos, base_kind, gap)?;
        gap = GapInfo::default();
    }
}

pub(super) fn lex_interpolation_body(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    interpolation_start: usize,
) -> Result<(), LexV5Error> {
    let mut gap = GapInfo::default();
    let mut depth = 1usize;

    while depth > 0 {
        support::skip_trivia_and_affixes(bytes, pos, &mut gap, |start| {
            LexV5Error::UnterminatedBlockComment { start }
        })?;

        if *pos >= bytes.len() {
            return Err(LexV5Error::UnterminatedInterpolation {
                start: interpolation_start,
            });
        }

        let token_start = *pos;
        let b = bytes[*pos];

        if b == b'#'
            && let Some(pounds) = scan_raw_string_pounds(bytes, *pos)
        {
            strings::lex_raw_string_with_interpolation(input, bytes, pos, out, gap, pounds)?;
            gap = GapInfo::default();
            continue;
        }

        if b == b'"' {
            if support::starts_with(bytes, *pos, b"\"\"\"") {
                strings::lex_multiline_string_with_interpolation(input, bytes, pos, out, gap)?;
            } else {
                strings::lex_string_with_interpolation(input, bytes, pos, out, gap)?;
            }

            gap = GapInfo::default();
            continue;
        }

        let base_kind = lex_non_string_token(bytes, pos, input, token_start)?;
        push_token(input, out, token_start, *pos, base_kind, gap)?;
        gap = GapInfo::default();

        match base_kind {
            PklTok::LParen => depth = depth.saturating_add(1),
            PklTok::RParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(());
                }
            }
            _ => {}
        }
    }

    Ok(())
}

fn push_token(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
    kind: PklTok,
    gap: GapInfo,
) -> Result<(), LexV5Error> {
    let _ = support::checked_slice(input, start, end, |start, end| {
        LexV5Error::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        kind,
        Span::new(start, end),
        gap,
    ));
    Ok(())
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

#[allow(clippy::too_many_lines)]
fn lex_non_string_token(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV5Error> {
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
                return Err(LexV5Error::UnexpectedByte {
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
                return Err(LexV5Error::UnexpectedByte {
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
            return Err(LexV5Error::UnexpectedByte {
                byte_idx: *pos,
                byte: b,
            });
        }
    })
}

fn lex_ident_or_keyword(
    bytes: &[u8],
    pos: &mut usize,
    input: &str,
    start: usize,
) -> Result<PklTok, LexV5Error> {
    support::scan_ident(bytes, pos);
    let ident = support::checked_slice(input, start, *pos, |start, end| {
        LexV5Error::NonCharBoundarySpan { start, end }
    })?;

    Ok(match ident {
        "module" => PklTok::Module,
        "import" => PklTok::Import,
        "amends" => PklTok::Amends,
        _ => PklTok::Identifier,
    })
}

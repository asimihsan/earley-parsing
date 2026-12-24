// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::LexV5Error;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;
use earley_parsing_helpers::lex::strings;

use crate::lex::support;

pub(super) fn lex_string_with_interpolation(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV5Error> {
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
                return Err(LexV5Error::UnterminatedStringByNewline { start: start_quote });
            }
            b'\\' => {
                segment_start = lex_normal_escape_or_interpolation(
                    input,
                    bytes,
                    pos,
                    out,
                    segment_start,
                    start_quote,
                )?;
            }
            _ => *pos += 1,
        }
    }

    if *pos >= bytes.len() {
        return Err(LexV5Error::UnterminatedString { start: start_quote });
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

pub(super) fn lex_multiline_string_with_interpolation(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV5Error> {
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
                push_string_part(input, out, segment_start, newline_start)?;

                support::consume_newline(bytes, pos);
                let newline_end = *pos;

                let _ = support::checked_slice(input, newline_start, newline_end, |start, end| {
                    LexV5Error::NonCharBoundarySpan { start, end }
                })?;
                out.push(FullToken::new_without_lexeme(
                    PklTok::StringNewline,
                    Span::new(newline_start, newline_end),
                    GapInfo::default(),
                ));

                segment_start = *pos;
            }
            b'\\' => {
                segment_start = lex_normal_escape_or_interpolation(
                    input,
                    bytes,
                    pos,
                    out,
                    segment_start,
                    start_delim,
                )?;
            }
            _ => *pos += 1,
        }
    }

    if *pos >= bytes.len() {
        return Err(LexV5Error::UnterminatedString { start: start_delim });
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

pub(super) fn lex_raw_string_with_interpolation(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
    pounds: usize,
) -> Result<(), LexV5Error> {
    let start_delim = *pos;
    *pos += pounds;

    let quote = *pos;
    *pos += 1;

    let _ = support::checked_slice(input, start_delim, *pos, |start, end| {
        LexV5Error::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        PklTok::StringStart,
        Span::new(start_delim, *pos),
        leading_gap,
    ));

    let mut segment_start = *pos;
    while *pos < bytes.len() {
        match bytes[*pos] {
            b'\n' | b'\r' => return Err(LexV5Error::UnterminatedStringByNewline { start: quote }),
            b'"' if is_raw_string_end(bytes, *pos, pounds) => break,
            b'\\' => {
                if let Some(len) = raw_interpolation_len(bytes, *pos, pounds) {
                    let escape_start = *pos;
                    push_string_part(input, out, segment_start, escape_start)?;

                    *pos += len;
                    let _ = support::checked_slice(input, escape_start, *pos, |start, end| {
                        LexV5Error::NonCharBoundarySpan { start, end }
                    })?;
                    out.push(FullToken::new_without_lexeme(
                        PklTok::InterpolationStart,
                        Span::new(escape_start, *pos),
                        GapInfo::default(),
                    ));

                    super::lex_interpolation_body(input, bytes, pos, out, escape_start)?;
                    segment_start = *pos;
                    continue;
                }

                *pos += 1;
            }
            _ => *pos += 1,
        }
    }

    if *pos >= bytes.len() {
        return Err(LexV5Error::UnterminatedString { start: quote });
    }

    let content_end = *pos;
    push_string_part(input, out, segment_start, content_end)?;

    let end_delim = *pos;
    *pos += 1 + pounds;

    let _ = support::checked_slice(input, end_delim, *pos, |start, end| {
        LexV5Error::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        PklTok::StringEnd,
        Span::new(end_delim, *pos),
        GapInfo::default(),
    ));

    Ok(())
}

fn matches_normal_interpolation_start(bytes: &[u8], start: usize) -> bool {
    bytes.get(start) == Some(&b'\\') && bytes.get(start + 1) == Some(&b'(')
}

fn lex_normal_escape_or_interpolation(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    segment_start: usize,
    unterminated_start: usize,
) -> Result<usize, LexV5Error> {
    let escape_start = *pos;

    if matches_normal_interpolation_start(bytes, escape_start) {
        push_string_part(input, out, segment_start, escape_start)?;

        *pos += 2;
        let _ = support::checked_slice(input, escape_start, *pos, |start, end| {
            LexV5Error::NonCharBoundarySpan { start, end }
        })?;
        out.push(FullToken::new_without_lexeme(
            PklTok::InterpolationStart,
            Span::new(escape_start, *pos),
            GapInfo::default(),
        ));

        super::lex_interpolation_body(input, bytes, pos, out, escape_start)?;
        return Ok(*pos);
    }

    push_string_part(input, out, segment_start, escape_start)?;

    *pos += 1;
    if *pos >= bytes.len() {
        return Err(LexV5Error::UnterminatedString {
            start: unterminated_start,
        });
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
            return Err(LexV5Error::InvalidStringEscape {
                escape_start,
                byte: other,
            });
        }
    };

    let escape_end = *pos;
    let _ = support::checked_slice(input, escape_start, escape_end, |start, end| {
        LexV5Error::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        kind,
        Span::new(escape_start, escape_end),
        GapInfo::default(),
    ));

    Ok(*pos)
}

fn raw_interpolation_len(bytes: &[u8], start: usize, pounds: usize) -> Option<usize> {
    if pounds == 0 || bytes.get(start) != Some(&b'\\') {
        return None;
    }

    let hashes_start = start + 1;
    let after_hashes = hashes_start + pounds;
    let end = after_hashes + 1;

    if end > bytes.len() {
        return None;
    }

    if bytes[hashes_start..after_hashes].iter().all(|b| *b == b'#') && bytes[after_hashes] == b'(' {
        Some(2 + pounds)
    } else {
        None
    }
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

fn push_string_part(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
) -> Result<(), LexV5Error> {
    let _ = support::checked_slice(input, start, end, |start, end| {
        LexV5Error::NonCharBoundarySpan { start, end }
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
) -> Result<PklTok, LexV5Error> {
    if *pos >= bytes.len() || bytes[*pos] != b'{' {
        let byte = bytes.get(*pos).copied().unwrap_or_default();
        return Err(LexV5Error::InvalidStringEscape { escape_start, byte });
    }

    let open_brace = *pos;
    let end =
        strings::scan_unicode_escape_braced(bytes, open_brace).map_err(|error| match error {
            strings::BracedUnicodeEscapeError::ExpectedOpenBrace { pos } => {
                let byte = bytes.get(pos).copied().unwrap_or_default();
                LexV5Error::InvalidStringEscape { escape_start, byte }
            }
            strings::BracedUnicodeEscapeError::Empty { close_brace } => {
                LexV5Error::InvalidUnicodeEscape {
                    byte_idx: close_brace,
                    byte: b'}',
                }
            }
            strings::BracedUnicodeEscapeError::InvalidByte { pos, byte } => {
                LexV5Error::InvalidUnicodeEscape {
                    byte_idx: pos,
                    byte,
                }
            }
            strings::BracedUnicodeEscapeError::Unterminated { open_brace: _ } => {
                LexV5Error::UnterminatedUnicodeEscape { escape_start }
            }
        })?;

    *pos = end;
    Ok(PklTok::StringEscapeUnicode)
}

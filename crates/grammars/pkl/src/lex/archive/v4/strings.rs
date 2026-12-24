// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::LexV4Error;
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;
use earley_parsing_helpers::lex::strings;

use crate::lex::support;

pub(super) fn lex_string_with_escapes(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV4Error> {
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
                return Err(LexV4Error::UnterminatedStringByNewline { start: start_quote });
            }
            b'\\' => {
                let escape_start = *pos;
                push_string_part(input, out, segment_start, escape_start)?;

                *pos += 1;
                if *pos >= bytes.len() {
                    return Err(LexV4Error::UnterminatedString { start: start_quote });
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
                        return Err(LexV4Error::InvalidStringEscape {
                            escape_start,
                            byte: other,
                        });
                    }
                };

                let escape_end = *pos;
                let _ = support::checked_slice(input, escape_start, escape_end, |start, end| {
                    LexV4Error::NonCharBoundarySpan { start, end }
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
        return Err(LexV4Error::UnterminatedString { start: start_quote });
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

pub(super) fn lex_multiline_string_with_escapes(
    input: &str,
    bytes: &[u8],
    pos: &mut usize,
    out: &mut Vec<FullToken>,
    leading_gap: GapInfo,
) -> Result<(), LexV4Error> {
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
                    LexV4Error::NonCharBoundarySpan { start, end }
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
                    return Err(LexV4Error::UnterminatedString { start: start_delim });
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
                        return Err(LexV4Error::InvalidStringEscape {
                            escape_start,
                            byte: other,
                        });
                    }
                };

                let escape_end = *pos;
                let _ = support::checked_slice(input, escape_start, escape_end, |start, end| {
                    LexV4Error::NonCharBoundarySpan { start, end }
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
        return Err(LexV4Error::UnterminatedString { start: start_delim });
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

pub(super) fn push_string_part(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
) -> Result<(), LexV4Error> {
    let _ = support::checked_slice(input, start, end, |start, end| {
        LexV4Error::NonCharBoundarySpan { start, end }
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
) -> Result<PklTok, LexV4Error> {
    if *pos >= bytes.len() || bytes[*pos] != b'{' {
        let byte = bytes.get(*pos).copied().unwrap_or_default();
        return Err(LexV4Error::InvalidStringEscape { escape_start, byte });
    }

    let open_brace = *pos;
    let end =
        strings::scan_unicode_escape_braced(bytes, open_brace).map_err(|error| match error {
            strings::BracedUnicodeEscapeError::ExpectedOpenBrace { pos } => {
                let byte = bytes.get(pos).copied().unwrap_or_default();
                LexV4Error::InvalidStringEscape { escape_start, byte }
            }
            strings::BracedUnicodeEscapeError::Empty { close_brace } => {
                LexV4Error::InvalidUnicodeEscape {
                    byte_idx: close_brace,
                    byte: b'}',
                }
            }
            strings::BracedUnicodeEscapeError::InvalidByte { pos, byte } => {
                LexV4Error::InvalidUnicodeEscape {
                    byte_idx: pos,
                    byte,
                }
            }
            strings::BracedUnicodeEscapeError::Unterminated { open_brace: _ } => {
                LexV4Error::UnterminatedUnicodeEscape { escape_start }
            }
        })?;

    *pos = end;
    Ok(PklTok::StringEscapeUnicode)
}

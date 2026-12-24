// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Current Pkl lexer implementation.
//!
//! This is a deterministic lexer for a non-string subset of Pkl with:
//! - doc comments (`///...`) as significant tokens,
//! - a BOF shebang token (`#!...`), and
//! - Unicode / backquoted identifiers.
//!
//! It reuses the earlier v6 behavior but is structured for future modularization.

use crate::lex::cursor;
use crate::lex::scan::{ident, numbers, trivia};
use crate::{FullToken, GapInfo, PklTok};
use earley_parsing_core::Span;
use earley_parsing_helpers::lex::backquoted_ident::BackquotedIdentifierScanError;
use earley_parsing_helpers::local_lexing::keyword_ident_cohort;
use std::error::Error;
use std::fmt;
use std::sync::OnceLock;

/// Errors that can occur while lexing with the current lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexCurrentError {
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
    /// Found an unterminated backquoted identifier (`` `...` ``).
    UnterminatedBackquotedIdentifier {
        /// Byte offset where the backquoted identifier started.
        start: usize,
    },
    /// Found a newline inside a backquoted identifier (`` `...` ``).
    BackquotedIdentifierContainsNewline {
        /// Byte offset of the newline byte.
        newline_pos: usize,
    },
    /// Found a token span that is not aligned to UTF-8 character boundaries.
    NonCharBoundarySpan {
        /// Byte offset where slicing would begin.
        start: usize,
        /// Byte offset where slicing would end.
        end: usize,
    },
}

impl fmt::Display for LexCurrentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedByte { byte_idx, byte } => {
                write!(f, "unexpected byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedBlockComment { start } => {
                write!(f, "unterminated block comment starting at {start}")
            }
            Self::UnterminatedBackquotedIdentifier { start } => {
                write!(f, "unterminated backquoted identifier starting at {start}")
            }
            Self::BackquotedIdentifierContainsNewline { newline_pos } => {
                write!(
                    f,
                    "newline in backquoted identifier at byte offset {newline_pos}"
                )
            }
            Self::NonCharBoundarySpan { start, end } => {
                write!(f, "non-char-boundary span [{start},{end})")
            }
        }
    }
}

impl Error for LexCurrentError {}

fn push_token(
    input: &str,
    out: &mut Vec<FullToken>,
    start: usize,
    end: usize,
    kind: PklTok,
    gap: GapInfo,
) -> Result<(), LexCurrentError> {
    let _ = cursor::checked_slice(input, start, end, |start, end| {
        LexCurrentError::NonCharBoundarySpan { start, end }
    })?;
    out.push(FullToken::new_without_lexeme(
        kind,
        Span::new(start, end),
        gap,
    ));
    Ok(())
}

fn scan_doc_comment(bytes: &[u8], start: usize) -> Option<usize> {
    if !cursor::starts_with(bytes, start, b"///") {
        return None;
    }

    let mut pos = start.saturating_add(3);
    while pos < bytes.len() {
        match bytes[pos] {
            b'\n' | b'\r' => break,
            _ => pos += 1,
        }
    }

    Some(pos)
}

/// Lex a Pkl input into significant tokens + gap metadata for a non-string subset.
///
/// This extends v0 with:
/// - `Shebang` tokenization at BOF,
/// - `DocComment` tokenization,
/// - Unicode and backquoted identifiers.
///
/// The returned token list always includes a trailing `eof` token.
///
/// # Errors
/// Returns an error if the input contains:
/// - unterminated block comments, or
/// - unterminated/invalid backquoted identifiers, or
/// - unsupported syntax for this subset.
#[allow(clippy::too_many_lines)]
pub fn lex_current(input: &str) -> Result<Vec<FullToken>, LexCurrentError> {
    let bytes = input.as_bytes();
    let mut pos = 0usize;
    let mut gap = GapInfo::default();
    let mut out = Vec::new();

    loop {
        trivia::skip_trivia_and_affixes_preserving_doc_comments(
            bytes,
            &mut pos,
            &mut gap,
            |start| LexCurrentError::UnterminatedBlockComment { start },
        )?;

        if pos >= bytes.len() {
            out.push(FullToken::new_without_lexeme(
                PklTok::Eof,
                Span::new(pos, pos),
                gap,
            ));
            return Ok(out);
        }

        let token_start = pos;

        if token_start == 0
            && cursor::starts_with(bytes, token_start, b"#!")
            && let Some(end) = trivia::scan_shebang_line(bytes, token_start)
        {
            pos = end;
            push_token(input, &mut out, token_start, pos, PklTok::Shebang, gap)?;
            gap = GapInfo::default();
            continue;
        }

        if let Some(end) = scan_doc_comment(bytes, token_start) {
            pos = end;
            push_token(input, &mut out, token_start, pos, PklTok::DocComment, gap)?;
            gap = GapInfo::default();
            continue;
        }

        if bytes[token_start] == b'`' {
            pos = earley_parsing_helpers::lex::backquoted_ident::scan_backquoted_identifier(
                bytes,
                token_start,
            )
            .map_err(|err| match err {
                BackquotedIdentifierScanError::ExpectedOpenBackquote { .. } => {
                    LexCurrentError::UnexpectedByte {
                        byte_idx: token_start,
                        byte: b'`',
                    }
                }
                BackquotedIdentifierScanError::DisallowedNewline { newline_pos } => {
                    LexCurrentError::BackquotedIdentifierContainsNewline { newline_pos }
                }
                BackquotedIdentifierScanError::Unterminated { start } => {
                    LexCurrentError::UnterminatedBackquotedIdentifier { start }
                }
            })?;

            // Upstream Pkl lexes backquoted identifiers as IDENTIFIER (never keyword).
            push_token(input, &mut out, token_start, pos, PklTok::Identifier, gap)?;
            gap = GapInfo::default();
            continue;
        }

        let b = bytes[token_start];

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
                if cursor::starts_with(bytes, pos, b"**") {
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
                if cursor::starts_with(bytes, pos, b"==") {
                    pos += 2;
                    PklTok::Equal
                } else {
                    pos += 1;
                    PklTok::Assign
                }
            }
            b'<' => {
                if cursor::starts_with(bytes, pos, b"<=") {
                    pos += 2;
                    PklTok::Lte
                } else {
                    pos += 1;
                    PklTok::Lt
                }
            }
            b'>' => {
                if cursor::starts_with(bytes, pos, b">=") {
                    pos += 2;
                    PklTok::Gte
                } else {
                    pos += 1;
                    PklTok::Gt
                }
            }
            b'&' => {
                if cursor::starts_with(bytes, pos, b"&&") {
                    pos += 2;
                    PklTok::And
                } else {
                    return Err(LexCurrentError::UnexpectedByte {
                        byte_idx: pos,
                        byte: b'&',
                    });
                }
            }
            b'|' => {
                if cursor::starts_with(bytes, pos, b"||") {
                    pos += 2;
                    PklTok::Or
                } else if cursor::starts_with(bytes, pos, b"|>") {
                    pos += 2;
                    PklTok::Pipe
                } else {
                    pos += 1;
                    PklTok::Union
                }
            }
            b'?' => {
                if cursor::starts_with(bytes, pos, b"?.") {
                    pos += 2;
                    PklTok::QDot
                } else if cursor::starts_with(bytes, pos, b"??") {
                    pos += 2;
                    PklTok::Coalesce
                } else {
                    pos += 1;
                    PklTok::Question
                }
            }
            b'!' => {
                if cursor::starts_with(bytes, pos, b"!!") {
                    pos += 2;
                    PklTok::NonNull
                } else if cursor::starts_with(bytes, pos, b"!=") {
                    pos += 2;
                    PklTok::NotEqual
                } else {
                    pos += 1;
                    PklTok::Not
                }
            }
            b',' => {
                pos += 1;
                PklTok::Comma
            }
            b'.' => {
                if pos + 1 < bytes.len() && bytes[pos + 1].is_ascii_digit() {
                    numbers::scan_dot_number(bytes, &mut pos);
                    PklTok::Float
                } else {
                    pos += 1;
                    PklTok::Dot
                }
            }
            b':' => {
                pos += 1;
                PklTok::Colon
            }
            b'0'..=b'9' => match numbers::scan_number(bytes, &mut pos) {
                numbers::NumberKind::Int => PklTok::Int,
                numbers::NumberKind::Float => PklTok::Float,
                numbers::NumberKind::Hex => PklTok::Hex,
                numbers::NumberKind::Bin => PklTok::Bin,
                numbers::NumberKind::Oct => PklTok::Oct,
            },
            _ => {
                if let Some(end) = ident::scan_ident_pkl(input, token_start) {
                    pos = end;
                    lex_ident_or_keyword(input, token_start, pos)?
                } else {
                    return Err(LexCurrentError::UnexpectedByte {
                        byte_idx: pos,
                        byte: b,
                    });
                }
            }
        };

        push_token(input, &mut out, token_start, pos, base_kind, gap)?;
        gap = GapInfo::default();
    }
}

fn lex_ident_or_keyword(input: &str, start: usize, end: usize) -> Result<PklTok, LexCurrentError> {
    let ident_text = cursor::checked_slice(input, start, end, |start, end| {
        LexCurrentError::NonCharBoundarySpan { start, end }
    })?;

    // Keep keyword inventory intentionally small (bridge task). Build this from
    // a helper-defined identifier-vs-keyword cohort so keyword policy remains
    // explicit and reusable while lexing behavior stays unchanged.
    let token = keyword_lexeme_table()
        .iter()
        .find_map(|(lexeme, kind)| (*lexeme == ident_text).then_some(*kind))
        .unwrap_or(PklTok::Identifier);

    Ok(token)
}

fn keyword_lexeme_table() -> &'static [(&'static str, PklTok)] {
    static KEYWORD_LEXEMES: OnceLock<Vec<(&'static str, PklTok)>> = OnceLock::new();

    KEYWORD_LEXEMES
        .get_or_init(|| {
            keyword_ident_cohort(
                PklTok::Identifier,
                [PklTok::Module, PklTok::Import, PklTok::Amends, PklTok::As],
            )
            .into_iter()
            .skip(1)
            .filter_map(|kind| keyword_lexeme(kind).map(|lexeme| (lexeme, kind)))
            .collect()
        })
        .as_slice()
}

const fn keyword_lexeme(kind: PklTok) -> Option<&'static str> {
    match kind {
        PklTok::Module => Some("module"),
        PklTok::Import => Some("import"),
        PklTok::Amends => Some("amends"),
        PklTok::As => Some("as"),
        _ => None,
    }
}

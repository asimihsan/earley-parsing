// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSONC lexer producing `LexToken<JsonTok>` values with spans (lexemes optional).
//!
//! JSONC is *not* JSON: comments are out-of-spec for strict JSON and are only
//! accepted when explicitly using this lexer module.

use crate::json::JsonTok;
use crate::json::lex_support::{scan_literal, scan_number, scan_string};
use earley_parsing_core::{LexToken, Span};

#[derive(Clone, Copy, Debug)]
struct ErrorSpan {
    start: usize,
    end: usize,
}

/// Lex a JSONC input into tokens.
///
/// Invalid input yields a single `JsonTok::Invalid` token at the error span
/// to ensure downstream parsing rejects the input deterministically.
#[must_use]
pub fn lex(input: &str) -> Vec<LexToken<JsonTok>> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        match skip_ws_and_comments(bytes, i) {
            Ok(next) => i = next,
            Err(span) => {
                push_invalid(&mut tokens, input.len(), span.start, span.end);
                break;
            }
        }

        if i >= bytes.len() {
            break;
        }

        match lex_one(bytes, i, &mut tokens) {
            Ok(next) => i = next,
            Err(span) => {
                push_invalid(&mut tokens, input.len(), span.start, span.end);
                break;
            }
        }
    }

    tokens
}

fn skip_ws_and_comments(bytes: &[u8], start: usize) -> Result<usize, ErrorSpan> {
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\n' | b'\r' | b'\t' => {
                i += 1;
            }
            b'/' => match bytes.get(i + 1) {
                Some(b'/') => {
                    i = skip_line_comment(bytes, i);
                }
                Some(b'*') => match skip_block_comment(bytes, i) {
                    Ok(next) => i = next,
                    Err(end) => {
                        return Err(ErrorSpan { start: i, end });
                    }
                },
                _ => return Ok(i),
            },
            _ => return Ok(i),
        }
    }
    Ok(i)
}

const fn skip_line_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start.saturating_add(2);
    while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
    }
    i
}

const fn skip_block_comment(bytes: &[u8], start: usize) -> Result<usize, usize> {
    let mut i = start.saturating_add(2);
    while i + 1 < bytes.len() {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return Ok(i + 2);
        }
        i += 1;
    }
    Err(bytes.len())
}

fn lex_one(
    bytes: &[u8],
    start: usize,
    tokens: &mut Vec<LexToken<JsonTok>>,
) -> Result<usize, ErrorSpan> {
    let i = start;
    match bytes[i] {
        b'{' => {
            push_token(tokens, JsonTok::LBrace, i, i + 1);
            Ok(i + 1)
        }
        b'}' => {
            push_token(tokens, JsonTok::RBrace, i, i + 1);
            Ok(i + 1)
        }
        b'[' => {
            push_token(tokens, JsonTok::LBracket, i, i + 1);
            Ok(i + 1)
        }
        b']' => {
            push_token(tokens, JsonTok::RBracket, i, i + 1);
            Ok(i + 1)
        }
        b',' => {
            push_token(tokens, JsonTok::Comma, i, i + 1);
            Ok(i + 1)
        }
        b':' => {
            push_token(tokens, JsonTok::Colon, i, i + 1);
            Ok(i + 1)
        }
        b'"' => match scan_string(bytes, i) {
            Ok(end) => {
                push_token(tokens, JsonTok::String, i, end);
                Ok(end)
            }
            Err(end) => Err(ErrorSpan { start: i, end }),
        },
        b'-' | b'0'..=b'9' => match scan_number(bytes, i) {
            Ok(end) => {
                push_token(tokens, JsonTok::Number, i, end);
                Ok(end)
            }
            Err(end) => Err(ErrorSpan { start: i, end }),
        },
        b't' => scan_literal(bytes, i, b"true").map_or(
            Err(ErrorSpan {
                start: i,
                end: i + 1,
            }),
            |end| {
                push_token(tokens, JsonTok::True, i, end);
                Ok(end)
            },
        ),
        b'f' => scan_literal(bytes, i, b"false").map_or(
            Err(ErrorSpan {
                start: i,
                end: i + 1,
            }),
            |end| {
                push_token(tokens, JsonTok::False, i, end);
                Ok(end)
            },
        ),
        b'n' => scan_literal(bytes, i, b"null").map_or(
            Err(ErrorSpan {
                start: i,
                end: i + 1,
            }),
            |end| {
                push_token(tokens, JsonTok::Null, i, end);
                Ok(end)
            },
        ),
        _ => Err(ErrorSpan {
            start: i,
            end: i + 1,
        }),
    }
}

fn push_token(tokens: &mut Vec<LexToken<JsonTok>>, kind: JsonTok, start: usize, end: usize) {
    tokens.push(LexToken::new_without_lexeme(kind, Span::new(start, end)));
}

fn push_invalid(tokens: &mut Vec<LexToken<JsonTok>>, input_len: usize, start: usize, end: usize) {
    let end = end.max(start + 1).min(input_len);
    push_token(tokens, JsonTok::Invalid, start, end);
}

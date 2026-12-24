// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSON lexer producing `LexToken<JsonTok>` values with spans (lexemes optional).

use super::lex_support::{scan_literal, scan_number, scan_string};
use super::tokens::JsonTok;
use earley_parsing_core::{LexToken, Span};

/// Lex a JSON input into tokens.
///
/// Invalid input yields a single `JsonTok::Invalid` token at the error span
/// to ensure downstream parsing rejects the input deterministically.
#[must_use]
pub fn lex(input: &str) -> Vec<LexToken<JsonTok>> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\n' | b'\r' | b'\t' => {
                i += 1;
            }
            b'{' => {
                push_token(&mut tokens, JsonTok::LBrace, i, i + 1);
                i += 1;
            }
            b'}' => {
                push_token(&mut tokens, JsonTok::RBrace, i, i + 1);
                i += 1;
            }
            b'[' => {
                push_token(&mut tokens, JsonTok::LBracket, i, i + 1);
                i += 1;
            }
            b']' => {
                push_token(&mut tokens, JsonTok::RBracket, i, i + 1);
                i += 1;
            }
            b',' => {
                push_token(&mut tokens, JsonTok::Comma, i, i + 1);
                i += 1;
            }
            b':' => {
                push_token(&mut tokens, JsonTok::Colon, i, i + 1);
                i += 1;
            }
            b'"' => match scan_string(bytes, i) {
                Ok(end) => {
                    push_token(&mut tokens, JsonTok::String, i, end);
                    i = end;
                }
                Err(end) => {
                    push_invalid(&mut tokens, input, i, end);
                    break;
                }
            },
            b'-' | b'0'..=b'9' => match scan_number(bytes, i) {
                Ok(end) => {
                    push_token(&mut tokens, JsonTok::Number, i, end);
                    i = end;
                }
                Err(end) => {
                    push_invalid(&mut tokens, input, i, end);
                    break;
                }
            },
            b't' => {
                if let Some(end) = scan_literal(bytes, i, b"true") {
                    push_token(&mut tokens, JsonTok::True, i, end);
                    i = end;
                } else {
                    push_invalid(&mut tokens, input, i, i + 1);
                    break;
                }
            }
            b'f' => {
                if let Some(end) = scan_literal(bytes, i, b"false") {
                    push_token(&mut tokens, JsonTok::False, i, end);
                    i = end;
                } else {
                    push_invalid(&mut tokens, input, i, i + 1);
                    break;
                }
            }
            b'n' => {
                if let Some(end) = scan_literal(bytes, i, b"null") {
                    push_token(&mut tokens, JsonTok::Null, i, end);
                    i = end;
                } else {
                    push_invalid(&mut tokens, input, i, i + 1);
                    break;
                }
            }
            _ => {
                push_invalid(&mut tokens, input, i, i + 1);
                break;
            }
        }
    }

    tokens
}

fn push_token(tokens: &mut Vec<LexToken<JsonTok>>, kind: JsonTok, start: usize, end: usize) {
    tokens.push(LexToken::new_without_lexeme(kind, Span::new(start, end)));
}

fn push_invalid(tokens: &mut Vec<LexToken<JsonTok>>, input: &str, start: usize, end: usize) {
    let end = end.max(start + 1).min(input.len());
    push_token(tokens, JsonTok::Invalid, start, end);
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSON token kinds used by the grammar and lexer.

use std::fmt;

/// Token kinds for the JSON grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JsonTok {
    /// `{` token.
    LBrace,
    /// `}` token.
    RBrace,
    /// `[` token.
    LBracket,
    /// `]` token.
    RBracket,
    /// `,` token.
    Comma,
    /// `:` token.
    Colon,
    /// String literal token.
    String,
    /// Number literal token.
    Number,
    /// `true` literal token.
    True,
    /// `false` literal token.
    False,
    /// `null` literal token.
    Null,
    /// Whitespace trivia token (text-mode local-lexing only).
    ///
    /// This token kind:
    /// - does **not** appear in the JSON grammar,
    /// - is only recognized by the text-mode lexer, and
    /// - is configured as trivia with canonicalization enabled.
    Whitespace,
    /// Invalid token produced on lexical errors.
    Invalid,
}

impl fmt::Display for JsonTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::LBrace => "{",
            Self::RBrace => "}",
            Self::LBracket => "[",
            Self::RBracket => "]",
            Self::Comma => ",",
            Self::Colon => ":",
            Self::String => "string",
            Self::Number => "number",
            Self::True => "true",
            Self::False => "false",
            Self::Null => "null",
            Self::Whitespace => "<ws>",
            Self::Invalid => "<invalid>",
        };
        write!(f, "{label}")
    }
}

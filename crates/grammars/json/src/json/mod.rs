// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSON grammar, lexer, and token definitions.

pub mod grammar_builder;
pub(crate) mod lex_support;
pub mod lexer;
pub mod text;
pub mod tokens;

/// JSON token kinds.
pub use tokens::JsonTok;

/// Lex JSON input into tokens with spans and lexemes.
pub use lexer::lex;

/// Build the JSON grammar using the core `GrammarBuilder` API.
pub use grammar_builder::{JsonGrammarBuilderError, grammar_builder};

/// Parse JSON input from text using text-mode local lexing.
pub use text::{JsonTextParseError, parse_text_unbounded};

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Text-mode (local-lexing) JSON parsing.
//!
//! This module wires:
//! - the JSON grammar (`grammar_builder()`),
//! - a per-terminal lexer (`TerminalLex<JsonTok>`) + lex config (`LexConfig<JsonTok>`),
//! - deterministic selection (`LongestThenPriority`, via `TextLanguageKit`),
//! - and trivia canonicalization for whitespace.

use super::grammar_builder::JsonGrammarBuilderError;
use super::lex_support::{scan_literal, scan_number, scan_string};
use super::tokens::JsonTok;
use earley_parsing_core::{ParseResult, TextParseError, TextParseOptions};
use earley_parsing_helpers::local_lexing::{
    TextLanguageKit, TextLexerKit, TextLexerKitBuilder, TriviaProfileBasic, trivia_profile_basic,
};
use std::error::Error;
use std::fmt;

/// Errors that can occur while parsing JSON in text-mode (local-lexing).
#[derive(Debug)]
pub enum JsonTextParseError {
    /// Failed to build the JSON grammar.
    Grammar(JsonGrammarBuilderError),
    /// Failed during text-mode local-lexing parsing.
    Text(TextParseError<JsonTok>),
}

impl fmt::Display for JsonTextParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Grammar(error) => write!(f, "JSON text-mode grammar error: {error}"),
            Self::Text(error) => write!(f, "JSON text-mode parse error: {error}"),
        }
    }
}

impl Error for JsonTextParseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Grammar(error) => Some(error),
            Self::Text(error) => Some(error),
        }
    }
}

impl From<JsonGrammarBuilderError> for JsonTextParseError {
    fn from(value: JsonGrammarBuilderError) -> Self {
        Self::Grammar(value)
    }
}

impl From<TextParseError<JsonTok>> for JsonTextParseError {
    fn from(value: TextParseError<JsonTok>) -> Self {
        Self::Text(value)
    }
}

fn scan_json_string(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    scan_string(bytes, start).ok()
}

fn scan_json_number(bytes: &[u8], start: usize) -> Option<usize> {
    match bytes.get(start)? {
        b'-' | b'0'..=b'9' => scan_number(bytes, start).ok(),
        _ => None,
    }
}

fn scan_json_true(bytes: &[u8], start: usize) -> Option<usize> {
    scan_literal(bytes, start, b"true")
}

fn scan_json_false(bytes: &[u8], start: usize) -> Option<usize> {
    scan_literal(bytes, start, b"false")
}

fn scan_json_null(bytes: &[u8], start: usize) -> Option<usize> {
    scan_literal(bytes, start, b"null")
}

fn json_text_kit() -> TextLexerKit<JsonTok> {
    let trivia_profile = TriviaProfileBasic::new().with_ascii_whitespace(JsonTok::Whitespace);
    trivia_profile_basic(
        TextLexerKitBuilder::new(),
        trivia_profile,
        [JsonTok::Whitespace],
    )
    .lexer(|b| {
        b.single_bytes([
            (JsonTok::LBrace, b'{'),
            (JsonTok::RBrace, b'}'),
            (JsonTok::LBracket, b'['),
            (JsonTok::RBracket, b']'),
            (JsonTok::Comma, b','),
            (JsonTok::Colon, b':'),
        ])
        .scanner_bytes_option(JsonTok::String, scan_json_string)
        .scanner_bytes_option(JsonTok::Number, scan_json_number)
        .scanner_bytes_option(JsonTok::True, scan_json_true)
        .scanner_bytes_option(JsonTok::False, scan_json_false)
        .scanner_bytes_option(JsonTok::Null, scan_json_null)
    })
    .build()
}

/// Parse JSON input directly from UTF-8 text using local-lexing.
///
/// This is a convenience wrapper over
/// [`earley_parsing_core::Parser::parse_text_unbounded`]
/// that configures:
/// - a JSON [`TerminalLex`] implementation,
/// - `LongestThenPriority` selection,
/// - and whitespace trivia canonicalization.
///
/// # Errors
/// Returns [`JsonTextParseError`] if the grammar cannot be built or if local
/// lexing fails due to invalid configuration or lexer contract violations.
pub fn parse_text_unbounded(
    input: &str,
    options: TextParseOptions,
) -> Result<ParseResult<JsonTok>, JsonTextParseError> {
    let grammar = super::grammar_builder::grammar_builder()?;
    let mut lang = TextLanguageKit::new(grammar, json_text_kit());
    Ok(lang.parse_text_unbounded(input, options)?)
}

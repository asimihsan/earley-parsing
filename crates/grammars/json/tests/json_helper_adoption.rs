// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Cross-language helper adoption smoke checks for JSON grammar wiring.

use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_grammars::json::{JsonTok, grammar_builder};

fn parse_options() -> ParseOptions {
    ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build()
}

#[test]
fn json_helper_migrated_grammar_still_accepts_scalar_value() {
    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = Parser::new(grammar);

    let result = parser.parse(&[JsonTok::Number], parse_options());
    assert!(result.accepted, "JSON Number token should parse as a Value");
}

#[test]
fn json_helper_migrated_grammar_rejects_invalid_terminal() {
    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = Parser::new(grammar);

    let result = parser.parse(&[JsonTok::Invalid], parse_options());
    assert!(
        !result.accepted,
        "JSON Invalid token should not parse as a Value"
    );
}

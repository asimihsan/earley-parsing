// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! JSON text-mode (local-lexing) acceptance tests.

use earley_parsing_core::{ParseOptions, TextParseOptions};
use earley_parsing_grammars::json::{grammar_builder, lex, parse_text_unbounded};

#[test]
fn token_stream_and_text_mode_accept_the_same_representative_input() {
    // Keep this input small but representative (object + array + literals + whitespace).
    let input = r#"
    { "a" : [ true , false , null , 123 , "x" ] }
    "#;

    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = earley_parsing_core::Parser::new(grammar);

    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let tokens = lex(input);
    let token_stream = parser.parse(&tokens, options);
    assert!(
        token_stream.accepted,
        "token-stream JSON should accept input"
    );

    let text_options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let text_mode = parse_text_unbounded(input, text_options)
        .unwrap_or_else(|error| panic!("text-mode parse failed: {error}"));
    assert!(text_mode.accepted, "text-mode JSON should accept input");
}

#[test]
fn token_stream_and_text_mode_both_reject_invalid_json_strings() {
    // High surrogate without a following low surrogate is invalid JSON.
    let input = r#"{"a":"\uD800"}"#;

    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = earley_parsing_core::Parser::new(grammar);

    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let tokens = lex(input);
    let token_stream = parser.parse(&tokens, options);
    assert!(
        !token_stream.accepted,
        "token-stream JSON should reject invalid string input"
    );

    let text_options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let text_mode = parse_text_unbounded(input, text_options)
        .unwrap_or_else(|error| panic!("text-mode parse failed: {error}"));
    assert!(
        !text_mode.accepted,
        "text-mode JSON should reject invalid string input"
    );
}

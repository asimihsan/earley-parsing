// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "../support/mod.rs"]
mod support;

use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v2;
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_default,
    lex_fixture_as_parse_tokens, lex_input_as_parse_tokens,
};

#[test]
fn pkl_grammar_expr_v2_accepts_expr_postfix_ok_and_extracts_cst() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_postfix_ok");

    let grammar = pkl_grammar_expr_v2()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v2: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v2: {}",
        input_path.display()
    );
    assert_eq!(
        result.parse_count,
        Some(ParseCount::One),
        "expected unambiguous parse count for {}",
        input_path.display()
    );

    let cst = extract_deterministic_cst_default(&result, &parser, &tokens, &input, &input_path);
    assert_all_terminals_have_lexemes(&cst);
    assert!(
        input.contains("f(1)[2]"),
        "fixture content sanity check failed for {}",
        input_path.display()
    );
}

#[test]
fn pkl_grammar_expr_v2_rejects_expr_postfix_newline_bad_fixture() {
    let (tokens, _input, input_path) = lex_fixture_as_parse_tokens("expr_postfix_newline_bad");

    let grammar = pkl_grammar_expr_v2()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v2: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        !result.accepted,
        "fixture should be rejected by pkl_grammar_expr_v2 (newline before '['): {}",
        input_path.display()
    );
}

#[test]
fn pkl_grammar_expr_v2_rejects_call_when_lparen_is_after_break() {
    let input = "f\n(1)";
    let tokens = lex_input_as_parse_tokens(input).expect("lex should succeed");

    let grammar = pkl_grammar_expr_v2().expect("build grammar");
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        !result.accepted,
        "expected newline-separated call to be rejected: {input:?}"
    );
}

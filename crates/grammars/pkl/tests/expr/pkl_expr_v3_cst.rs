// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "../support/mod.rs"]
mod support;

use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v3;
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_default,
    lex_fixture_as_parse_tokens,
};

#[test]
fn pkl_grammar_expr_v3_accepts_expr_unary_minus_ok_and_extracts_cst() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_unary_minus_ok");

    let grammar = pkl_grammar_expr_v3()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v3: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v3: {}",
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
}

#[test]
fn pkl_grammar_expr_v3_rejects_expr_binary_minus_newline_bad_fixture() {
    let (tokens, _input, input_path) = lex_fixture_as_parse_tokens("expr_binary_minus_newline_bad");

    let grammar = pkl_grammar_expr_v3()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v3: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        !result.accepted,
        "fixture should be rejected by pkl_grammar_expr_v3 (newline before binary '-'): {}",
        input_path.display()
    );
}

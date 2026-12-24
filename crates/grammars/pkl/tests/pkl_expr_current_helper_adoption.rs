// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "support/mod.rs"]
mod support;

use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::PklParseTok;
use earley_parsing_pkl::grammar::pkl_grammar_expr_current;
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_with_internal,
    lex_fixture_as_parse_tokens,
};

#[test]
fn pkl_expr_current_helper_migrated_grammar_accepts_expr_fixture() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_ops");

    let grammar = pkl_grammar_expr_current()
        .unwrap_or_else(|error| panic!("failed to build current pkl expr grammar: {error}"));
    let parser = Parser::<PklParseTok>::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_current: {}",
        input_path.display()
    );
    assert_eq!(
        result.parse_count,
        Some(ParseCount::One),
        "expected unambiguous parse count for {}",
        input_path.display()
    );

    let cst =
        extract_deterministic_cst_with_internal(&result, &parser, &tokens, &input, &input_path);
    assert_all_terminals_have_lexemes(&cst);
}

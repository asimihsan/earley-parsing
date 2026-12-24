// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "../support/mod.rs"]
mod support;

use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v7;
use earley_parsing_pkl::{PklParseTok, PklTok};
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_with_internal,
    lex_fixture_as_parse_tokens, subtree_contains_tok,
};

#[test]
fn pkl_grammar_expr_v7_keyword_and_literal_atoms_are_accepted() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_keyword_literals_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v7: {}",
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

    for tok in [
        PklTok::Module,
        PklTok::This,
        PklTok::Outer,
        PklTok::True,
        PklTok::False,
        PklTok::Null,
    ] {
        assert!(
            subtree_contains_tok(&cst, tok),
            "expected CST to include token {:?} for {}",
            tok,
            input_path.display()
        );
    }
}

#[test]
fn pkl_grammar_expr_v7_string_literal_atoms_are_accepted() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_string_literals_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v7: {}",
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

    for tok in [
        PklTok::StringStart,
        PklTok::StringEscapeNewline,
        PklTok::StringMultiStart,
        PklTok::StringNewline,
    ] {
        assert!(
            subtree_contains_tok(&cst, tok),
            "expected CST to include token {:?} for {}",
            tok,
            input_path.display()
        );
    }
}

fn build_parser_and_options() -> (Parser<PklParseTok>, ParseOptions) {
    let grammar = pkl_grammar_expr_v7()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v7: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    (parser, options)
}

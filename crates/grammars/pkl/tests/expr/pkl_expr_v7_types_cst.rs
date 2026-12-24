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
    find_infix_operands_tok, lex_fixture_as_parse_tokens, lex_input_as_parse_tokens,
    subtree_contains_tok,
};

#[test]
fn pkl_grammar_expr_v7_is_precedence_and_type_union_nullable_match_operator_table() {
    let (tokens, input, input_path) =
        lex_fixture_as_parse_tokens("expr_is_precedence_and_type_union_nullable_ok");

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

    // Expected grouping for: `a < b is Foo | Bar? == c`
    //
    // comparisons > is/as > equality
    let (eq_lhs, _eq_rhs) = find_infix_operands_tok(&cst, PklTok::Equal)
        .unwrap_or_else(|| panic!("missing '==' CST node for {}", input_path.display()));

    let (is_lhs, is_rhs) = find_infix_operands_tok(eq_lhs, PklTok::Is).unwrap_or_else(|| {
        panic!(
            "missing 'is' node under '==' lhs in {}",
            input_path.display()
        )
    });

    let (_lt_lhs, _lt_rhs) = find_infix_operands_tok(is_lhs, PklTok::Lt).unwrap_or_else(|| {
        panic!(
            "missing '<' node under 'is' lhs in {}",
            input_path.display()
        )
    });

    assert!(
        subtree_contains_tok(is_rhs, PklTok::Union),
        "expected RHS of `is` to be a union type"
    );
    assert!(
        subtree_contains_tok(is_rhs, PklTok::Question),
        "expected RHS of `is` to include a nullable type (`?`)"
    );
}

#[test]
fn pkl_grammar_expr_v7_as_rhs_type_args_are_parsed_as_type() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_as_type_args_ok");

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

    let (_lhs, rhs) = find_infix_operands_tok(&cst, PklTok::As)
        .unwrap_or_else(|| panic!("missing 'as' CST node for {}", input_path.display()));

    assert!(
        subtree_contains_tok(rhs, PklTok::Lt),
        "expected type args to include '<'"
    );
    assert!(
        subtree_contains_tok(rhs, PklTok::Comma),
        "expected type args to include ','"
    );
    assert!(
        subtree_contains_tok(rhs, PklTok::Gt),
        "expected type args to include '>'"
    );
}

#[test]
fn pkl_grammar_expr_v7_is_rhs_union_default_star_is_accepted() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_is_union_default_ok");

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

    let (_lhs, rhs) = find_infix_operands_tok(&cst, PklTok::Is)
        .unwrap_or_else(|| panic!("missing 'is' CST node for {}", input_path.display()));

    assert!(
        subtree_contains_tok(rhs, PklTok::Union),
        "expected RHS type to be a union type"
    );
    assert!(
        subtree_contains_tok(rhs, PklTok::Star),
        "expected RHS type to include a default marker '*'"
    );
}

#[test]
fn pkl_grammar_expr_v7_rejects_is_rhs_expression() {
    let input = "a is 1";
    let (parser, options) = build_parser_and_options();

    let tokens = lex_input_as_parse_tokens(input).unwrap_or_else(|err| panic!("lex failed: {err}"));
    let result = parser.parse(&tokens, options);
    assert!(
        !result.accepted,
        "expected `a is 1` to be rejected because `is` requires a type RHS"
    );
}

#[test]
fn pkl_grammar_expr_v7_rejects_is_rhs_default_without_union() {
    let input = "a is *Foo";
    let (parser, options) = build_parser_and_options();

    let tokens = lex_input_as_parse_tokens(input).unwrap_or_else(|err| panic!("lex failed: {err}"));
    let result = parser.parse(&tokens, options);
    assert!(
        !result.accepted,
        "expected `a is *Foo` to be rejected because '*' is only valid inside a union type"
    );
}

#[test]
fn pkl_grammar_expr_v7_rejects_is_rhs_union_multiple_defaults() {
    let input = "a is Foo | *Bar | *Baz";
    let (parser, options) = build_parser_and_options();

    let tokens = lex_input_as_parse_tokens(input).unwrap_or_else(|err| panic!("lex failed: {err}"));
    let result = parser.parse(&tokens, options);
    assert!(
        !result.accepted,
        "expected multiple defaults in a union type to be rejected"
    );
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

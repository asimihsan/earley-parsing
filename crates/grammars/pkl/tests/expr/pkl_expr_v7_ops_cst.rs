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
    find_infix_operands_kind, find_infix_operands_tok, lex_fixture_as_parse_tokens,
    subtree_contains_tok,
};

#[test]
fn pkl_grammar_expr_v7_pipe_is_left_associative() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_pipe_left_assoc_ok");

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

    let (pipe_lhs, pipe_rhs) = find_infix_operands_tok(&cst, PklTok::Pipe)
        .unwrap_or_else(|| panic!("missing '|>' CST node for {}", input_path.display()));
    assert!(
        subtree_contains_tok(pipe_lhs, PklTok::Pipe),
        "expected left-assoc '|>': outermost lhs should contain another '|>'"
    );
    assert!(
        !subtree_contains_tok(pipe_rhs, PklTok::Pipe),
        "expected left-assoc '|>': outermost rhs should not contain another '|>'"
    );
}

#[test]
fn pkl_grammar_expr_v7_int_div_and_mod_bind_like_mul_ops() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_int_div_mod_precedence_ok");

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

    // For: `x + a ~/ b % c * d / e - f`
    //
    // multiplicative ops are tighter than +/-, and are left-associative together:
    //   ((((a ~/ b) % c) * d) / e)
    let (minus_lhs, _minus_rhs) = find_infix_operands_kind(&cst, PklParseTok::MinusBinaryEligible)
        .unwrap_or_else(|| {
            panic!(
                "missing binary '-' CST node (MinusBinaryEligible) for {}",
                input_path.display()
            )
        });

    let (_plus_lhs, plus_rhs) =
        find_infix_operands_tok(minus_lhs, PklTok::Plus).unwrap_or_else(|| {
            panic!(
                "missing '+' CST node under '-' lhs for {}",
                input_path.display()
            )
        });

    let (div_lhs, _div_rhs) = find_infix_operands_tok(plus_rhs, PklTok::Div).unwrap_or_else(|| {
        panic!(
            "missing '/' CST node under '+' rhs for {}",
            input_path.display()
        )
    });

    let (star_lhs, _star_rhs) =
        find_infix_operands_tok(div_lhs, PklTok::Star).unwrap_or_else(|| {
            panic!(
                "missing '*' CST node under '/' lhs for {}",
                input_path.display()
            )
        });

    let (mod_lhs, _mod_rhs) = find_infix_operands_tok(star_lhs, PklTok::Mod).unwrap_or_else(|| {
        panic!(
            "missing '%' CST node under '*' lhs for {}",
            input_path.display()
        )
    });

    let (_int_div_lhs, _int_div_rhs) = find_infix_operands_tok(mod_lhs, PklTok::IntDiv)
        .unwrap_or_else(|| {
            panic!(
                "missing '~/' CST node under '%' lhs for {}",
                input_path.display()
            )
        });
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

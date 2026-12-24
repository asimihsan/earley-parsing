// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "../support/mod.rs"]
mod support;

use earley_parsing_core::cst::CstNode;
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v6;
use earley_parsing_pkl::{PklParseTok, PklTok};
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_default,
    lex_fixture_as_parse_tokens, subtree_contains_tok,
};

#[test]
fn pkl_grammar_expr_v6_precedence_matches_upstream_operator_table() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_bool_precedence_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v6: {}",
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

    // Expected grouping for: `a <= b != c && d || e ?? f`
    //
    // comparisons > equality > && > || > ??
    let (coalesce_lhs, _coalesce_rhs) =
        find_infix_operands(&cst, PklTok::Coalesce).unwrap_or_else(|| {
            panic!(
                "failed to find '??' application node in CST for {}",
                input_path.display()
            )
        });

    let (or_lhs, _or_rhs) = find_infix_operands(coalesce_lhs, PklTok::Or).unwrap_or_else(|| {
        panic!(
            "failed to find '||' node under coalesce lhs in {}",
            input_path.display()
        )
    });

    let (and_lhs, _and_rhs) = find_infix_operands(or_lhs, PklTok::And).unwrap_or_else(|| {
        panic!(
            "failed to find '&&' node under or lhs in {}",
            input_path.display()
        )
    });

    let (neq_lhs, _neq_rhs) = find_infix_operands(and_lhs, PklTok::NotEqual).unwrap_or_else(|| {
        panic!(
            "failed to find '!=' node under and lhs in {}",
            input_path.display()
        )
    });

    let (_lte_lhs, _lte_rhs) = find_infix_operands(neq_lhs, PklTok::Lte).unwrap_or_else(|| {
        panic!(
            "failed to find '<=' node under '!=' lhs in {}",
            input_path.display()
        )
    });
}

#[test]
fn pkl_grammar_expr_v6_or_and_equal_are_left_associative() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_bool_left_assoc_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v6: {}",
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

    // For: `a == b == c || d || e`
    //
    // left-assoc means:
    // - outermost `||` lhs contains another `||`, rhs does not
    // - outermost `==` lhs contains another `==`, rhs does not
    let (or_lhs, or_rhs) =
        find_infix_operands(&cst, PklTok::Or).unwrap_or_else(|| panic!("missing '||' CST node"));
    assert!(
        subtree_contains_tok(or_lhs, PklTok::Or),
        "expected left-assoc '||': outermost lhs should contain another '||'"
    );
    assert!(
        !subtree_contains_tok(or_rhs, PklTok::Or),
        "expected left-assoc '||': outermost rhs should not contain another '||'"
    );

    let (eq_lhs, eq_rhs) =
        find_infix_operands(&cst, PklTok::Equal).unwrap_or_else(|| panic!("missing '==' CST node"));
    assert!(
        subtree_contains_tok(eq_lhs, PklTok::Equal),
        "expected left-assoc '==': outermost lhs should contain another '=='"
    );
    assert!(
        !subtree_contains_tok(eq_rhs, PklTok::Equal),
        "expected left-assoc '==': outermost rhs should not contain another '=='"
    );
}

fn build_parser_and_options() -> (Parser<PklParseTok>, ParseOptions) {
    let grammar = pkl_grammar_expr_v6()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v6: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    (parser, options)
}

fn find_infix_operands(
    node: &CstNode<PklParseTok>,
    tok: PklTok,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    let target = PklParseTok::Base(tok);
    let infix_node = find_first_node_with_direct_terminal(node, &|kind| kind == target)?;

    let (CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. }) = infix_node
    else {
        return None;
    };

    let op_idx = children.iter().position(|child| match child {
        CstNode::Terminal { kind, .. } => *kind == target,
        _ => false,
    })?;

    if op_idx == 0 || op_idx + 1 >= children.len() {
        return None;
    }

    Some((&children[op_idx - 1], &children[op_idx + 1]))
}

fn find_first_node_with_direct_terminal<'a>(
    node: &'a CstNode<PklParseTok>,
    pred: &dyn Fn(PklParseTok) -> bool,
) -> Option<&'a CstNode<PklParseTok>> {
    match node {
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            if children.iter().any(|child| match child {
                CstNode::Terminal { kind, .. } => pred(*kind),
                _ => false,
            }) {
                return Some(node);
            }
            for child in children {
                if let Some(found) = find_first_node_with_direct_terminal(child, pred) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

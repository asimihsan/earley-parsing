// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "../support/mod.rs"]
mod support;

use earley_parsing_core::cst::CstNode;
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v4;
use earley_parsing_pkl::{PklParseTok, PklTok};
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_default,
    lex_fixture_as_parse_tokens, subtree_contains_terminal,
};

#[test]
fn pkl_grammar_expr_v4_accepts_member_access_and_binds_tighter_than_unary_minus() {
    let (tokens, input, input_path) =
        lex_fixture_as_parse_tokens("expr_member_access_unary_minus_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v4: {}",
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

    // For the upstream-intended parse `-(1.2.abs)`, the member-access subtree
    // (the `postfix -> postfix member_suffix` node) should NOT include the `-`
    // token in its base expression.
    let (base, _suffix) = find_member_access_base(&cst)
        .unwrap_or_else(|| panic!("failed to find member-access application node in CST"));
    assert!(
        !subtree_contains_minus(base),
        "expected member access to bind tighter than unary '-' (base of '.abs' should not contain '-')"
    );
}

#[test]
fn pkl_grammar_expr_v4_accepts_pow_and_unary_minus_binds_tighter_than_pow() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_unary_minus_pow_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v4: {}",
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

    // Upstream-intended parse is `(-1.0) ** 0.0`, so within the pow application
    // node, the left operand must contain the `-` token.
    let (lhs, _rhs) = find_pow_operands(&cst)
        .unwrap_or_else(|| panic!("failed to find pow application node in CST"));
    assert!(
        subtree_contains_minus(lhs),
        "expected unary '-' to bind tighter than '**' (pow lhs should contain '-')"
    );
}

#[test]
fn pkl_grammar_expr_v4_pow_is_right_associative() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_pow_right_assoc_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v4: {}",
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

    let (lhs, rhs) = find_pow_operands(&cst)
        .unwrap_or_else(|| panic!("failed to find pow application node in CST"));
    assert!(
        !subtree_contains_pow(lhs),
        "expected right-assoc '**': outermost pow lhs should not contain another '**'"
    );
    assert!(
        subtree_contains_pow(rhs),
        "expected right-assoc '**': outermost pow rhs should contain another '**'"
    );
}

#[test]
fn pkl_grammar_expr_v4_accepts_extended_numeric_literals() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_numeric_literals_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v4: {}",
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

fn build_parser_and_options() -> (Parser<PklParseTok>, ParseOptions) {
    let grammar = pkl_grammar_expr_v4()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v4: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    (parser, options)
}

fn subtree_contains_minus(node: &CstNode<PklParseTok>) -> bool {
    subtree_contains_terminal(node, &|kind| {
        matches!(
            kind,
            PklParseTok::MinusBinaryEligible | PklParseTok::MinusUnaryOnly
        )
    })
}

fn subtree_contains_pow(node: &CstNode<PklParseTok>) -> bool {
    subtree_contains_terminal(node, &|kind| kind == PklParseTok::Base(PklTok::Pow))
}

fn find_pow_operands(
    node: &CstNode<PklParseTok>,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    let pow_node =
        find_first_node_with_direct_terminal(node, &|kind| kind == PklParseTok::Base(PklTok::Pow))?;

    let (CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. }) = pow_node
    else {
        return None;
    };

    let pow_idx = children.iter().position(|child| match child {
        CstNode::Terminal { kind, .. } => *kind == PklParseTok::Base(PklTok::Pow),
        _ => false,
    })?;

    if pow_idx == 0 || pow_idx + 1 >= children.len() {
        return None;
    }

    Some((&children[pow_idx - 1], &children[pow_idx + 1]))
}

fn find_member_access_base(
    node: &CstNode<PklParseTok>,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    find_lowest_member_access_application(node)
}

fn find_lowest_member_access_application(
    node: &CstNode<PklParseTok>,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    match node {
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                if let Some(found) = find_lowest_member_access_application(child) {
                    return Some(found);
                }
            }

            let suffix_idx = children.iter().position(is_member_suffix_node)?;
            if children.len() < 2 {
                return None;
            }

            let base_idx = usize::from(suffix_idx == 0);
            Some((&children[base_idx], &children[suffix_idx]))
        }
        _ => None,
    }
}

fn is_member_suffix_node(node: &CstNode<PklParseTok>) -> bool {
    match node {
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            children.iter().any(|child| {
                matches!(
                    child,
                    CstNode::Terminal {
                        kind: PklParseTok::Base(PklTok::Dot),
                        ..
                    }
                )
            })
        }
        _ => false,
    }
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

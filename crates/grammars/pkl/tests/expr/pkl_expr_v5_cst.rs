// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

#[path = "../support/mod.rs"]
mod support;

use earley_parsing_core::cst::CstNode;
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_expr_v5;
use earley_parsing_pkl::{PklParseTok, PklTok};
use support::{
    assert_all_terminals_have_lexemes, extract_deterministic_cst_default,
    lex_fixture_as_parse_tokens, subtree_contains_terminal,
};

#[test]
fn pkl_grammar_expr_v5_coalesce_is_right_associative() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_coalesce_right_assoc_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v5: {}",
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

    let (lhs, rhs) = find_coalesce_operands(&cst)
        .unwrap_or_else(|| panic!("failed to find coalesce application node in CST"));
    assert!(
        !subtree_contains_coalesce(lhs),
        "expected right-assoc '??': outermost coalesce lhs should not contain another '??'"
    );
    assert!(
        subtree_contains_coalesce(rhs),
        "expected right-assoc '??': outermost coalesce rhs should contain another '??'"
    );
}

#[test]
fn pkl_grammar_expr_v5_accepts_null_safe_member_access() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_qdot_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v5: {}",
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
        subtree_contains_terminal(&cst, &|kind| kind == PklParseTok::Base(PklTok::QDot)),
        "expected CST to contain 'qdot' terminal"
    );
}

#[test]
fn pkl_grammar_expr_v5_non_null_applies_to_qualified_access() {
    let (tokens, input, input_path) = lex_fixture_as_parse_tokens("expr_non_null_ok");

    let (parser, options) = build_parser_and_options();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_expr_v5: {}",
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

    let operand = find_non_null_application_operand(&cst)
        .unwrap_or_else(|| panic!("failed to find non-null application node in CST"));
    assert!(
        subtree_contains_terminal(operand, &|kind| kind == PklParseTok::Base(PklTok::Dot)),
        "expected '!!' to apply to the qualified access expression (operand should contain '.')"
    );
}

fn build_parser_and_options() -> (Parser<PklParseTok>, ParseOptions) {
    let grammar = pkl_grammar_expr_v5()
        .unwrap_or_else(|err| panic!("failed to build pkl expr grammar v5: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    (parser, options)
}

fn subtree_contains_coalesce(node: &CstNode<PklParseTok>) -> bool {
    subtree_contains_terminal(node, &|kind| kind == PklParseTok::Base(PklTok::Coalesce))
}

fn find_coalesce_operands(
    node: &CstNode<PklParseTok>,
) -> Option<(&CstNode<PklParseTok>, &CstNode<PklParseTok>)> {
    let coalesce_node = find_first_node_with_direct_terminal(node, &|kind| {
        kind == PklParseTok::Base(PklTok::Coalesce)
    })?;

    let (CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. }) = coalesce_node
    else {
        return None;
    };

    let op_idx = children.iter().position(|child| match child {
        CstNode::Terminal { kind, .. } => *kind == PklParseTok::Base(PklTok::Coalesce),
        _ => false,
    })?;

    if op_idx == 0 || op_idx + 1 >= children.len() {
        return None;
    }

    Some((&children[op_idx - 1], &children[op_idx + 1]))
}

fn find_non_null_application_operand(node: &CstNode<PklParseTok>) -> Option<&CstNode<PklParseTok>> {
    match node {
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                if let Some(found) = find_non_null_application_operand(child) {
                    return Some(found);
                }
            }

            if children.len() >= 2
                && subtree_contains_terminal(children.last()?, &|kind| {
                    kind == PklParseTok::Base(PklTok::NonNull)
                })
            {
                return Some(&children[children.len() - 2]);
            }

            None
        }
        _ => None,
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

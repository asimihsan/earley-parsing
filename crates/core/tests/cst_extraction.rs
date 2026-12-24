// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! CST extraction tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod support;

use earley_parsing_core::ParseOptions;
use earley_parsing_core::Parser;
use earley_parsing_core::cst::{CstNode, CstOptions};
use earley_parsing_core::forest::Traversal;
use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use std::sync::Arc;
use support::init_tracing;

use fixtures::{ambiguous_addition_grammar, ambiguous_addition_tokens, s_to_epsilon, sequence_a_b};

fn contains_nonterminal<T: earley_parsing_core::TokenKind>(
    node: &CstNode<T>,
    target: earley_parsing_core::NonTerm,
) -> bool {
    match node {
        CstNode::Terminal { .. } | CstNode::Epsilon { .. } => false,
        CstNode::NonTerminal {
            symbol, children, ..
        } => *symbol == target || children.iter().any(|c| contains_nonterminal(c, target)),
        CstNode::Hidden { children, .. } => {
            children.iter().any(|c| contains_nonterminal(c, target))
        }
    }
}

fn hidden_node_count<T: earley_parsing_core::TokenKind>(node: &CstNode<T>) -> usize {
    match node {
        CstNode::Terminal { .. } | CstNode::Epsilon { .. } => 0,
        CstNode::NonTerminal { children, .. } => children.iter().map(hidden_node_count).sum(),
        CstNode::Hidden { children, .. } => {
            1 + children.iter().map(hidden_node_count).sum::<usize>()
        }
    }
}

fn terminals<T: earley_parsing_core::TokenKind>(
    node: &CstNode<T>,
) -> Vec<(T, earley_parsing_core::Span)> {
    let mut out = Vec::new();
    collect_terminals(node, &mut out);
    out
}

fn collect_terminals<T: earley_parsing_core::TokenKind>(
    node: &CstNode<T>,
    out: &mut Vec<(T, earley_parsing_core::Span)>,
) {
    match node {
        CstNode::Terminal {
            kind, input_span, ..
        } => out.push((*kind, *input_span)),
        CstNode::Epsilon { .. } => {}
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                collect_terminals(child, out);
            }
        }
    }
}

#[test]
fn cst_flattens_binarization_nodes() {
    init_tracing();
    let grammar = sequence_a_b();
    let parser = Parser::new(grammar);
    let tokens = [Tok::A, Tok::B];

    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        symbol,
        production,
        input_span,
        children,
        ..
    } = cst
    else {
        panic!("expected non-terminal root");
    };

    assert_eq!(symbol, parser.grammar().start);
    assert_eq!(production, 0);
    assert_eq!(input_span.start(), 0);
    assert_eq!(input_span.end(), 2);

    assert_eq!(children.len(), 2, "S -> A B should have 2 children");

    let terms = terminals(&CstNode::NonTerminal {
        symbol,
        production,
        input_span,
        source_span: None,
        children,
    });

    assert_eq!(terms.len(), 2);
    assert_eq!(terms[0].0, Tok::A);
    assert_eq!(terms[0].1, earley_parsing_core::Span::new(0, 1));
    assert_eq!(terms[1].0, Tok::B);
    assert_eq!(terms[1].1, earley_parsing_core::Span::new(1, 2));
}

#[test]
fn cst_flattens_long_rhs_binarization_chain() {
    init_tracing();
    // Grammar: S -> A B C
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::A), Symbol::T(Tok::B), Symbol::T(Tok::C)]);
    let grammar = Arc::new(builder.build().unwrap());

    let parser = Parser::new(grammar);
    let tokens = [Tok::A, Tok::B, Tok::C];

    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let terms = terminals(&cst);
    assert_eq!(terms.len(), 3);
    assert_eq!(terms[0].0, Tok::A);
    assert_eq!(terms[1].0, Tok::B);
    assert_eq!(terms[2].0, Tok::C);
}

#[test]
fn cst_epsilon_nodes_can_be_toggled() {
    init_tracing();
    let grammar = s_to_epsilon();
    let parser = Parser::new(grammar);
    let tokens: [Tok; 0] = [];

    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let with_eps = result
        .cst(
            parser.grammar(),
            &tokens,
            CstOptions {
                include_epsilons: true,
                include_internal: false,
            },
        )
        .expect("cst with epsilons");

    match with_eps {
        CstNode::NonTerminal {
            children,
            input_span,
            ..
        } => {
            assert_eq!(input_span, earley_parsing_core::Span::new(0, 0));
            assert_eq!(children.len(), 1);
            assert!(matches!(children[0], CstNode::Epsilon { .. }));
        }
        other => panic!("expected non-terminal root, got {other:?}"),
    }

    let without_eps = result
        .cst(
            parser.grammar(),
            &tokens,
            CstOptions {
                include_epsilons: false,
                include_internal: false,
            },
        )
        .expect("cst without epsilons");

    match without_eps {
        CstNode::NonTerminal { children, .. } => {
            assert_eq!(children, [] as [CstNode<Tok>; 0]);
        }
        other => panic!("expected non-terminal root, got {other:?}"),
    }
}

#[test]
fn parse_result_cst_is_deterministic_alt0_for_ambiguity() {
    init_tracing();
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar);
    let tokens = ambiguous_addition_tokens();

    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let forest = result.forest.as_ref().unwrap();
    let root = forest
        .root(Symbol::N(parser.grammar().start), tokens.len())
        .expect("root");

    let trees: Vec<_> = Traversal::new(forest, root).collect();
    assert_eq!(trees.len(), 2);

    let opts = CstOptions::default();
    let from_result = result.cst(parser.grammar(), &tokens, opts).expect("cst");
    let from_tree0 = trees[0]
        .to_cst(parser.grammar(), &tokens, opts)
        .expect("cst tree 0");

    assert_eq!(from_result, from_tree0);
}

#[test]
fn cst_traversal_enumerates_all_csts_for_ambiguity() {
    init_tracing();
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar);
    let tokens = ambiguous_addition_tokens();

    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let csts = result
        .csts(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst iterator")
        .collect::<Result<Vec<_>, _>>()
        .expect("cst extraction");

    assert_eq!(csts.len(), 2);
    assert_ne!(
        csts[0], csts[1],
        "ambiguous grammar should yield distinct CSTs"
    );
}

#[test]
fn cst_can_hide_or_include_internal_helper_nonterminals() {
    init_tracing();

    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    let item = builder.nt("Item").unwrap();
    builder.rule(item).rhs([Symbol::T(Tok::A)]);

    let parts = builder.sep_by0_parts(list, item, &Tok::B);
    let grammar = Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::A, Tok::B, Tok::A];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let hidden = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst hidden");
    assert!(
        !contains_nonterminal(&hidden, parts.nonempty),
        "internal helper symbol should not appear when include_internal=false"
    );
    assert!(
        hidden_node_count(&hidden) > 0,
        "expected at least one Hidden marker when internal nodes are hidden"
    );

    let included = result
        .cst(
            parser.grammar(),
            &tokens,
            CstOptions {
                include_epsilons: true,
                include_internal: true,
            },
        )
        .expect("cst include internal");
    assert!(
        contains_nonterminal(&included, parts.nonempty),
        "expected internal helper symbol to appear when include_internal=true"
    );
    assert_eq!(
        hidden_node_count(&included),
        0,
        "Hidden markers should not appear when internal nodes are included"
    );
}

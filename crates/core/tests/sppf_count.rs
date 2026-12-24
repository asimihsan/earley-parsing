// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Integration tests for SPPF traversal and counting parses.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod instautils;
mod support;

use earley_parsing_core::forest::{ParseCount, ParseForest, Traversal, TreeNode};
use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser, TokenKind};
use fixtures::{
    ambiguous_addition_grammar, ambiguous_addition_tokens, parentheses_grammar, s_to_epsilon,
    simple_parentheses_tokens,
};
use instautils::sppf_insta_settings;
use std::sync::Arc;
use support::init_tracing;
use tracing::trace;

// Helper to run parser and return (accepted, sppf)
fn parse(g: Arc<Grammar<Tok>>, tokens: &[Tok]) -> (bool, ParseForest<Tok>) {
    let result = Parser::new(g).parse(tokens, ParseOptions::default());
    (result.accepted, result.forest.expect("forest"))
}

/// Ambiguous addition grammar S → S + S | id should report Many parses for
/// input `id + id + id` and Traversal should yield exactly two trees.
#[test]
fn ambiguous_addition_parse_count_and_traversal() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();
    let (accepted, forest) = parse(g.clone(), &tokens);
    trace!("accepted: {:?}", accepted);
    assert!(accepted, "Input should be accepted");
    trace!("sppf: {:#?}", forest);

    // Root node exists.
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    trace!("root: {:?}", root);
    assert_eq!(forest.parse_count(root), ParseCount::Many);

    // Traversal should yield exactly 2 trees for this ambiguous grammar.
    // The grammar S → S + S | id with input "id + id + id" has exactly 2 derivations:
    // 1. ((id + id) + id) - left associative
    // 2. (id + (id + id)) - right associative
    let trees: Vec<_> = Traversal::new(&forest, root).collect();
    assert_eq!(
        trees.len(),
        2,
        "Catalan(2) = 2 derivations for ambiguous addition"
    );

    let first_three: Vec<_> = trees.iter().take(3).collect();
    trace!("first_three: {:?}", first_three);

    assert_eq!(first_three.len(), 2);

    // Extract and visualize the two different parse trees
    println!("\nTwo different parse trees for 'id + id + id':");
    for (i, parse_tree) in first_three.iter().enumerate() {
        println!("\n--- Parse Tree {} ---", i + 1);
        let tree = parse_tree.to_tree();
        print_tree(&tree, 0);

        // Generate Mermaid diagram
        let mermaid = parse_tree.to_mermaid(&g);
        println!("\nMermaid diagram:");
        println!("{mermaid}");
    }
}

/// Helper function to print a tree with indentation
fn print_tree<T: TokenKind>(node: &TreeNode<T>, indent: usize) {
    let prefix = "  ".repeat(indent);
    match node {
        TreeNode::Terminal { symbol, span } => {
            println!("{prefix}{symbol:?} {span}");
        }
        TreeNode::Epsilon { span } => {
            println!("{prefix}ε {span}");
        }
        TreeNode::NonTerminal {
            symbol,
            production,
            span,
            children,
        } => {
            println!("{prefix}S{symbol} → (prod {production}) {span}");
            for child in children {
                print_tree(child, indent + 1);
            }
        }
        TreeNode::Intermediate {
            production,
            dot,
            span,
            children,
        } => {
            println!("{prefix}Intermediate(prod={production}, dot={dot}) {span}");
            for child in children {
                print_tree(child, indent + 1);
            }
        }
    }
}

/// Unambiguous parentheses grammar should return One parse.
#[test]
fn unambiguous_parentheses_count_is_one() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();
    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(accepted);

    let root = forest.root(Symbol::N(g.start), tokens.len()).unwrap();
    assert_eq!(forest.parse_count(root), ParseCount::One);

    // Traverse then print out the parse tree
    println!("Parse tree:");
    let mut trav = Traversal::new(&forest, root);
    let tree = trav.next().unwrap();
    print_tree(&tree.to_tree(), 0);

    // Generate Mermaid diagram
    let mermaid = tree.to_mermaid(&g);
    println!("\nMermaid diagram:");
    println!("{mermaid}");
}

/// Rejected input should yield Zero parses (no root).
#[test]
fn rejected_input_parse_count_zero() {
    init_tracing();

    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    let g = Arc::new(builder.build().unwrap());

    // Provide wrong token.
    let tokens = [Tok::B];
    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(!accepted);

    let root = forest.root(Symbol::N(g.start), tokens.len());
    assert!(root.is_none());
}

#[test]
fn epsilon_root_parse_count_and_traversal() {
    init_tracing();
    let g = s_to_epsilon();
    let tokens: [Tok; 0] = [];

    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(accepted, "Empty input should be accepted");

    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    assert_eq!(forest.parse_count(root), ParseCount::One);

    let trees: Vec<_> = Traversal::new(&forest, root).collect();
    assert_eq!(trees.len(), 1, "epsilon grammar should yield 1 tree");

    match trees[0].to_tree() {
        TreeNode::Epsilon { span } => {
            assert_eq!(span.start(), 0);
            assert_eq!(span.end(), 0);
        }
        other => panic!("expected epsilon tree, got {other:?}"),
    }
}

#[test]
fn epsilon_cycle_parse_count_is_many() {
    init_tracing();

    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::N(s)]).alt([]);
    let g = Arc::new(builder.build().unwrap());

    let tokens: [Tok; 0] = [];

    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(accepted, "Empty input should be accepted");

    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    assert_eq!(forest.parse_count(root), ParseCount::Many);
}

#[test]
fn ambiguous_addition_has_exactly_two_derivations() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(accepted, "Input should be accepted");

    let root = forest.root(Symbol::N(g.start), tokens.len()).unwrap();
    assert_eq!(forest.parse_count(root), ParseCount::Many);

    // This grammar should produce exactly 2 derivations (Catalan number for 2 operators)
    assert_eq!(
        Traversal::new(&forest, root).count(),
        2,
        "Grammar S → S + S | id with 'id + id + id' has exactly 2 derivations"
    );
}

// -----------------------------------------------------------------------------
// Snapshot tests for parse trees
// -----------------------------------------------------------------------------

#[test]
fn ambiguous_addition_traversal_snapshots() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(accepted, "Input should be accepted");

    let root = forest.root(Symbol::N(g.start), tokens.len()).unwrap();
    let trees: Vec<_> = Traversal::new(&forest, root).collect();
    assert_eq!(trees.len(), 2);

    sppf_insta_settings().bind(|| {
        insta::assert_ron_snapshot!("ambiguous_addition_tree_1", trees[0]);
        insta::assert_ron_snapshot!("ambiguous_addition_tree_2", trees[1]);
    });
}

#[test]
fn unambiguous_parentheses_traversal_snapshot() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();

    let (accepted, forest) = parse(g.clone(), &tokens);
    assert!(accepted);

    let root = forest.root(Symbol::N(g.start), tokens.len()).unwrap();
    let tree = Traversal::new(&forest, root).next().unwrap();

    sppf_insta_settings().bind(|| {
        insta::assert_ron_snapshot!("parentheses_single_tree", tree);
    });
}

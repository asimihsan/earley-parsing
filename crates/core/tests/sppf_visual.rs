// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Snapshot tests for SPPF visualization (Mermaid diagrams).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod support;

use earley_parsing_core::forest::Traversal;
use earley_parsing_core::grammar::{Grammar, Symbol};
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser};
use fixtures::{
    ambiguous_addition_grammar, ambiguous_addition_tokens, parentheses_grammar,
    simple_parentheses_tokens,
};
use std::sync::Arc;
use support::init_tracing;

fn parse(g: Arc<Grammar<Tok>>, tokens: &[Tok]) -> earley_parsing_core::ParseResult<Tok> {
    Parser::new(g).parse(tokens, ParseOptions::default())
}

#[test]
fn ambiguous_addition_traversal_snapshots() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted, "Input should be accepted");

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    let trees: Vec<_> = Traversal::new(forest, root).collect();
    assert_eq!(trees.len(), 2);

    let mermaid0 = trees[0].to_mermaid(&g);
    let mermaid1 = trees[1].to_mermaid(&g);

    insta::assert_snapshot!("ambiguous_addition_tree_1", mermaid0);
    insta::assert_snapshot!("ambiguous_addition_tree_2", mermaid1);
}

#[test]
fn unambiguous_parentheses_traversal_snapshot() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    let tree = Traversal::new(forest, root).next().unwrap();

    let mermaid = tree.to_mermaid(&g);

    insta::assert_snapshot!("parentheses_single_tree", mermaid);
}

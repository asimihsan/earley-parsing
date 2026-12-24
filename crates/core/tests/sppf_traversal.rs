// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Integration tests for SPPF traversal enumeration.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod instautils;
mod support;

use earley_parsing_core::forest::{ParseCount, Traversal};
use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser};
use fixtures::{ambiguous_addition_grammar, ambiguous_addition_tokens};
use instautils::sppf_insta_settings;
use std::sync::Arc;
use support::init_tracing;

fn parse(g: Arc<Grammar<Tok>>, tokens: &[Tok]) -> earley_parsing_core::ParseResult<Tok> {
    Parser::new(g).parse(tokens, ParseOptions::default())
}

#[test]
fn ambiguous_addition_has_exactly_two_derivations() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted, "Input should be accepted");

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    assert_eq!(forest.parse_count(root), ParseCount::Many);

    let traversal = Traversal::new(forest, root);
    let trees = traversal.collect::<Vec<_>>();

    // This grammar should produce exactly 2 derivations (Catalan number for 2 operators)
    assert_eq!(
        trees.len(),
        2,
        "Grammar S → S + S | id with 'id + id + id' has exactly 2 derivations"
    );

    sppf_insta_settings().bind(|| {
        insta::assert_ron_snapshot!("ambiguous_addition_traversal", trees);
    });
}

#[test]
fn traversal_root_unambiguous_root_with_ambiguous_descendant() {
    init_tracing();

    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    let a = builder.nt("A").unwrap();

    builder.rule(s).rhs([Symbol::N(a)]);
    builder
        .rule(a)
        .rhs([Symbol::N(a), Symbol::N(a)])
        .alt([Symbol::T(Tok::A)]);

    let g = Arc::new(builder.build().unwrap());
    let tokens = vec![Tok::A, Tok::A, Tok::A];

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted, "Input should be accepted");

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    let tree = Traversal::new(forest, root).next().expect("tree");
    assert_eq!(tree.root_id(), root, "Traversal should preserve the S root");
}

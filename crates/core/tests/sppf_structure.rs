// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Snapshot tests for the internal structure of the SPPF.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod instautils;
mod support;

use earley_parsing_core::forest::ParseForest;
use earley_parsing_core::grammar::Grammar;
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser};
use fixtures::{
    ambiguous_addition_grammar, ambiguous_addition_tokens, parentheses_grammar,
    simple_parentheses_tokens,
};
use instautils::sppf_insta_settings;
use std::sync::Arc;
use support::init_tracing;

fn parse(g: Arc<Grammar<Tok>>, tokens: &[Tok]) -> (bool, ParseForest<Tok>) {
    let result = Parser::new(g).parse(tokens, ParseOptions::default());
    (result.accepted, result.forest.expect("forest"))
}

#[test]
fn ambiguous_addition_sppf_structure_snapshot() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let (accepted, forest) = parse(g, &tokens);
    assert!(accepted);

    sppf_insta_settings().bind(|| {
        insta::assert_ron_snapshot!("ambiguous_addition_sppf_structure", forest);
    });
}

#[test]
fn parentheses_sppf_structure_snapshot() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();

    let (accepted, forest) = parse(g, &tokens);
    assert!(accepted);

    sppf_insta_settings().bind(|| {
        insta::assert_ron_snapshot!("parentheses_sppf_structure", forest);
    });
}

// Copyright 2025 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Regression tests for nullable-skip (Aycock–Horspool) handling.

#![allow(
    clippy::expect_used,
    clippy::many_single_char_names,
    clippy::unwrap_used
)]

use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser};
mod support;
use support::init_tracing;

#[test]
fn nullable_skip_allows_repeated_nullable_nonterminal() {
    init_tracing();
    // Grammar: S -> A A B ; A -> ε ; B -> 'b'
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    let a = builder.nt("A").unwrap();
    let b = builder.nt("B").unwrap();

    builder
        .rule(s)
        .rhs([Symbol::N(a), Symbol::N(a), Symbol::N(b)]);
    builder.rule(a).rhs([]);
    builder.rule(b).rhs([Symbol::T(Tok::B)]);

    let g = builder.build().unwrap();
    let tokens = [Tok::B];

    let result = Parser::new(g).parse(&tokens, ParseOptions::default());
    assert!(result.accepted, "Should accept nullable A A before 'b'");
    assert_eq!(result.parse_count, Some(ParseCount::One));
}

#[test]
fn nullable_skip_allows_nullable_chain() {
    init_tracing();
    // Grammar: S -> A B C ; A -> ε ; B -> ε ; C -> 'c'
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    let a = builder.nt("A").unwrap();
    let b = builder.nt("B").unwrap();
    let c = builder.nt("C").unwrap();

    builder
        .rule(s)
        .rhs([Symbol::N(a), Symbol::N(b), Symbol::N(c)]);
    builder.rule(a).rhs([]);
    builder.rule(b).rhs([]);
    builder.rule(c).rhs([Symbol::T(Tok::C)]);

    let g = builder.build().unwrap();
    let tokens = [Tok::C];

    let result = Parser::new(g).parse(&tokens, ParseOptions::default());
    assert!(result.accepted, "Should accept nullable chain before 'c'");
    assert_eq!(result.parse_count, Some(ParseCount::One));
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Snapshot tests for CST visualization (Mermaid diagrams).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod support;

use earley_parsing_core::cst::{CstOptions, CstVizOpts};
use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{LexToken, ParseOptions, Parser, Span};
use fixtures::{
    ambiguous_addition_grammar, ambiguous_addition_tokens, parentheses_grammar,
    simple_parentheses_tokens,
};
use std::sync::Arc;
use support::init_tracing;

fn parse(
    g: Arc<earley_parsing_core::grammar::Grammar<Tok>>,
    tokens: &[impl earley_parsing_core::TokenLike<Kind = Tok>],
) -> earley_parsing_core::ParseResult<Tok> {
    Parser::new(g).parse(tokens, ParseOptions::default())
}

#[test]
fn unambiguous_parentheses_cst_snapshot() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let cst = result
        .cst(&g, &tokens, CstOptions::default())
        .expect("cst extraction");
    let mermaid = cst.to_mermaid(&g);

    insta::assert_snapshot!("parentheses_single_cst", mermaid);
}

#[test]
fn ambiguous_addition_cst_snapshots() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let csts = result
        .csts(&g, &tokens, CstOptions::default())
        .expect("cst traversal")
        .collect::<Result<Vec<_>, _>>()
        .expect("cst extraction");
    assert_eq!(csts.len(), 2, "expected exactly two CSTs for ambiguity");

    let mut diagrams = csts
        .iter()
        .map(|cst| cst.to_mermaid(&g))
        .collect::<Vec<_>>();
    diagrams.sort();

    insta::assert_snapshot!("ambiguous_addition_cst_1", diagrams[0]);
    insta::assert_snapshot!("ambiguous_addition_cst_2", diagrams[1]);
}

#[test]
fn cst_mermaid_can_hide_epsilons() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let cst = result
        .cst(&g, &tokens, CstOptions::default())
        .expect("cst extraction");
    let mermaid = cst.to_mermaid_opts(
        &g,
        CstVizOpts {
            show_epsilons: false,
            ..CstVizOpts::default()
        },
    );

    assert!(
        !mermaid.contains('ε'),
        "expected epsilons to be hidden when show_epsilons=false"
    );
}

#[test]
fn cst_mermaid_can_splice_or_show_hidden_nodes() {
    init_tracing();

    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    let item = builder.nt("Item").unwrap();
    builder.rule(item).rhs([Symbol::T(Tok::A)]);

    let _parts = builder.sep_by0_parts(list, item, &Tok::B);
    let grammar = Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::A, Tok::B, Tok::A];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst extraction");

    let spliced = cst.to_mermaid(parser.grammar());
    assert!(
        !spliced.contains("Hidden"),
        "expected Hidden nodes to be spliced away by default"
    );

    let shown = cst.to_mermaid_opts(
        parser.grammar(),
        CstVizOpts {
            show_hidden: true,
            ..CstVizOpts::default()
        },
    );
    assert!(
        shown.contains("Hidden"),
        "expected Hidden nodes to be present when show_hidden=true"
    );
}

#[test]
fn cst_mermaid_can_include_terminal_lexemes() {
    init_tracing();

    // Grammar: S -> id + id
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Id), Symbol::T(Tok::Plus), Symbol::T(Tok::Id)]);

    let grammar = Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = vec![
        LexToken::new(Tok::Id, Span::new(0, 1), "x"),
        LexToken::new(Tok::Plus, Span::new(1, 2), "+"),
        LexToken::new(Tok::Id, Span::new(2, 3), "y"),
    ];

    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst extraction");

    let without = cst.to_mermaid(parser.grammar());
    assert!(
        !without.contains('x') && !without.contains('y'),
        "expected lexemes to be hidden by default"
    );

    let with = cst.to_mermaid_opts(
        parser.grammar(),
        CstVizOpts {
            show_lexemes: true,
            ..CstVizOpts::default()
        },
    );
    assert!(with.contains('x') && with.contains('y'));
}

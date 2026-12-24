// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Snapshot tests for **packed** SPPF visualization (Mermaid DAG diagrams).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod support;

use earley_parsing_core::forest::{PackedSppfLabelStyle, PackedSppfVizOpts, ParseCount, VizLimit};
use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser};
use fixtures::{
    ambiguous_addition_grammar, ambiguous_addition_tokens, parentheses_grammar, sequence_a_b,
    simple_parentheses_tokens,
};
use std::sync::Arc;
use support::init_tracing;

fn parse(g: Arc<Grammar<Tok>>, tokens: &[Tok]) -> earley_parsing_core::ParseResult<Tok> {
    Parser::new(g).parse(tokens, ParseOptions::default())
}

#[test]
fn ambiguous_addition_packed_sppf_mermaid_snapshot() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted, "Input should be accepted");

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");

    assert_eq!(forest.parse_count(root), ParseCount::Many);

    let mermaid = forest.to_packed_mermaid(root, &g);
    insta::assert_snapshot!("ambiguous_addition_packed_sppf", mermaid);
}

#[test]
fn unambiguous_sequence_ab_packed_sppf_mermaid_snapshot() {
    init_tracing();
    let g = sequence_a_b();
    let tokens = [Tok::A, Tok::B];

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");

    assert_eq!(forest.parse_count(root), ParseCount::One);

    let mermaid = forest.to_packed_mermaid(root, &g);
    insta::assert_snapshot!("sequence_ab_packed_sppf", mermaid);
}

#[test]
fn packed_sppf_mermaid_truncates_with_marker() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");

    let opts = PackedSppfVizOpts {
        limit: VizLimit {
            max_nodes: 12,
            max_edges: 20,
        },
        label_style: PackedSppfLabelStyle::Compact,
    };
    let mermaid = forest.to_packed_mermaid_opts(root, &g, opts);

    assert!(mermaid.starts_with("graph TD\n"));
    assert!(mermaid.contains("TRUNCATED"));
    assert!(mermaid.contains("truncated["));
    assert!(mermaid.contains("root --> truncated"));
}

#[test]
fn packed_sppf_mermaid_is_deterministic() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");

    let a = forest.to_packed_mermaid(root, &g);
    let b = forest.to_packed_mermaid(root, &g);

    assert_eq!(a, b);
}

#[test]
fn packed_sppf_mermaid_edges_reference_declared_nodes() {
    init_tracing();
    let g = ambiguous_addition_grammar();
    let tokens = ambiguous_addition_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");

    let mermaid = forest.to_packed_mermaid(root, &g);

    let declared = mermaid_declared_node_ids(&mermaid);
    assert!(declared.contains("root"), "diagram must declare root");

    for (from, to) in mermaid_edges(&mermaid) {
        assert!(
            declared.contains(from.as_str()),
            "edge references undeclared from-node: {from}"
        );
        assert!(
            declared.contains(to.as_str()),
            "edge references undeclared to-node: {to}"
        );
    }
}

#[test]
fn unambiguous_root_with_ambiguous_descendant_packed_sppf_snapshot() {
    init_tracing();

    // Grammar:
    //   S -> A
    //   A -> A A | 'a'
    //
    // Input: a a a
    //
    // The root symbol `S` has only one packed alternative, but the descendant `A` is ambiguous.
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    let a = builder.nt("A").unwrap();
    builder.rule(s).rhs([Symbol::N(a)]);
    builder
        .rule(a)
        .rhs([Symbol::N(a), Symbol::N(a)])
        .alt([Symbol::T(Tok::A)]);
    let g = Arc::new(builder.build().unwrap());
    let tokens = [Tok::A, Tok::A, Tok::A];

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");
    assert_eq!(forest.parse_count(root), ParseCount::Many);

    let mermaid = forest.to_packed_mermaid(root, &g);
    let root_packed_edges = mermaid
        .lines()
        .filter(|line| line.trim_start().starts_with("root --> p"))
        .count();
    assert_eq!(
        root_packed_edges, 1,
        "root should have exactly one packed alternative"
    );

    insta::assert_snapshot!("unambiguous_root_ambiguous_descendant_packed_sppf", mermaid);
}

#[test]
fn parentheses_contains_epsilon_in_packed_sppf_mermaid() {
    init_tracing();
    let g = parentheses_grammar();
    let tokens = simple_parentheses_tokens();

    let result = parse(g.clone(), &tokens);
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest.root(Symbol::N(g.start), tokens.len()).expect("root");

    let mermaid = forest.to_packed_mermaid(root, &g);
    assert!(
        mermaid.contains("-> ε"),
        "expected at least one epsilon node in the packed diagram"
    );
}

fn mermaid_declared_node_ids(mermaid: &str) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();

    for line in mermaid.lines() {
        let line = line.trim();
        if line.is_empty() || line == "graph TD" {
            continue;
        }
        if line.contains("-->") {
            continue;
        }
        let Some((id, _rest)) = line.split_once("[\"") else {
            continue;
        };
        out.insert(id.to_string());
    }

    out
}

fn mermaid_edges(mermaid: &str) -> Vec<(String, String)> {
    let mut edges = Vec::new();

    for line in mermaid.lines() {
        let line = line.trim();
        if !line.contains("-->") {
            continue;
        }
        let Some((from, rhs)) = line.split_once("-->") else {
            continue;
        };

        let from = from.trim();
        let rhs = rhs.trim();

        // Edge formats:
        // - `a --> b`
        // - `a -->|L| b`
        // - `a -->|R| b`
        let to = rhs.split_whitespace().last().unwrap_or_default();
        if !from.is_empty() && !to.is_empty() {
            edges.push((from.to_string(), to.to_string()));
        }
    }

    edges
}

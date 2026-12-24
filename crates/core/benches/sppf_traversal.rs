#![allow(missing_docs)]
// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0
#![allow(clippy::missing_docs_in_private_items)]
#![allow(clippy::expect_used)]
//! SPPF traversal and parse counting benchmarks.

use criterion::{AxisScale, BenchmarkId, Criterion, PlotConfiguration, criterion_group};
use earley_parsing_core::forest::{ParseCount, Traversal};
use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::parser::{ParseOptions, Parser};
use earley_parsing_core::test_util::Tok;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Duration;

fn bench_max_from_env(var: &str, default: usize) -> usize {
    std::env::var(var)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|&value| value > 0)
        .unwrap_or(default)
}

/// Create an ambiguous addition grammar: S → S + S | id
fn ambiguous_addition_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("Expr")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(Expr): {error}"));
    let expr = builder.start();
    builder
        .rule(expr)
        .rhs([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(expr)])
        .alt([Symbol::T(Tok::Id)]);
    Arc::new(builder.build().expect("grammar should build"))
}

/// Create unambiguous parentheses grammar: S → '(' S ')' | ε
fn unambiguous_parentheses_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LParen), Symbol::N(s), Symbol::T(Tok::RParen)]);
    builder.rule(s).rhs(Vec::<Symbol<Tok>>::new()); // ε
    Arc::new(builder.build().expect("grammar should build"))
}

/// Create arithmetic expression grammar with precedence
fn arithmetic_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("Expr")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(Expr): {error}"));
    let expr = builder.start();
    let term = builder
        .nt("Term")
        .unwrap_or_else(|error| panic!("failed to create nonterminal Term: {error}"));
    let factor = builder
        .nt("Factor")
        .unwrap_or_else(|error| panic!("failed to create nonterminal Factor: {error}"));

    builder
        .rule(expr)
        .rhs([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(term)])
        .alt([Symbol::N(term)]);
    builder
        .rule(term)
        .rhs([Symbol::N(term), Symbol::T(Tok::Star), Symbol::N(factor)])
        .alt([Symbol::N(factor)]);
    builder
        .rule(factor)
        .rhs([
            Symbol::T(Tok::LParen),
            Symbol::N(expr),
            Symbol::T(Tok::RParen),
        ])
        .alt([Symbol::T(Tok::Id)]);

    Arc::new(builder.build().expect("grammar should build"))
}

fn parse_count_unambiguous(c: &mut Criterion) {
    let grammar = unambiguous_parentheses_grammar();
    let tokens = [Tok::LParen, Tok::RParen];
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();

    c.bench_function("parse_count_unambiguous", |b| {
        b.iter(|| {
            let result = parser.parse(black_box(&tokens), options);
            assert!(result.accepted);

            let forest = result.forest.expect("forest should exist");
            let root = forest
                .root(Symbol::N(grammar.start), tokens.len())
                .expect("root should exist");
            black_box(forest.parse_count(root))
        });
    });
}

fn parse_count_ambiguous_scaling(c: &mut Criterion) {
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();
    let mut group = c.benchmark_group("parse_count_ambiguous_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for n_ops in [1, 2, 4, 8, 16, 32, 64, 128] {
        // Create input like "id + id + id + ..." with n_ops operators
        let mut tokens = vec![Tok::Id];
        for _ in 0..n_ops {
            tokens.push(Tok::Plus);
            tokens.push(Tok::Id);
        }

        group.bench_with_input(BenchmarkId::from_parameter(n_ops), &tokens, |b, tokens| {
            b.iter_with_setup(
                || {
                    let result = parser.parse(tokens, options);
                    assert!(result.accepted);
                    let forest = result.forest.expect("forest should exist");
                    let root = forest
                        .root(Symbol::N(grammar.start), tokens.len())
                        .expect("root should exist");
                    (forest, root)
                },
                |(forest, root)| black_box(forest.parse_count(root)),
            );
        });
    }
    group.finish();
}

fn traversal_single_tree(c: &mut Criterion) {
    let grammar = unambiguous_parentheses_grammar();
    let tokens = [Tok::LParen, Tok::RParen];
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();

    c.bench_function("traversal_single_tree", |b| {
        b.iter(|| {
            let result = parser.parse(black_box(&tokens), options);
            assert!(result.accepted);

            let forest = result.forest.expect("forest should exist");
            let root = forest
                .root(Symbol::N(grammar.start), tokens.len())
                .expect("root should exist");
            let traversal = Traversal::new(&forest, root);

            for tree in traversal {
                black_box(tree);
            }
        });
    });
}

fn traversal_ambiguous_scaling(c: &mut Criterion) {
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();
    let mut group = c.benchmark_group("traversal_ambiguous_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    // Traversal enumerates all parse trees (Catalan growth), so even moderate
    // `n_ops` becomes extremely slow. Default to a fast suite and allow opt-in
    // via `EARLEY_BENCH_TRAVERSAL_AMBIG_MAX_OPS`.
    let max_ops = bench_max_from_env("EARLEY_BENCH_TRAVERSAL_AMBIG_MAX_OPS", 8);
    for n_ops in [1, 2, 4, 8, 16] {
        if n_ops > max_ops {
            continue;
        }
        // Create input like "id + id + id + ..." with n_ops operators
        let mut tokens = vec![Tok::Id];
        for _ in 0..n_ops {
            tokens.push(Tok::Plus);
            tokens.push(Tok::Id);
        }

        group.bench_with_input(BenchmarkId::from_parameter(n_ops), &tokens, |b, tokens| {
            b.iter_with_setup(
                || {
                    let result = parser.parse(tokens, options);
                    assert!(result.accepted);
                    let forest = result.forest.expect("forest should exist");
                    let root = forest
                        .root(Symbol::N(grammar.start), tokens.len())
                        .expect("root should exist");
                    (forest, root)
                },
                |(forest, root)| {
                    let traversal = Traversal::new(&forest, root);
                    for tree in traversal {
                        black_box(tree);
                    }
                },
            );
        });
    }
    group.finish();
}

fn tree_to_mermaid_scaling(c: &mut Criterion) {
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();
    let mut group = c.benchmark_group("tree_to_mermaid_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for n_ops in [1, 2, 4, 8, 16, 32, 64, 128] {
        // Create input like "id + id + id + ..." with n_ops operators
        let mut tokens = vec![Tok::Id];
        for _ in 0..n_ops {
            tokens.push(Tok::Plus);
            tokens.push(Tok::Id);
        }

        group.bench_with_input(BenchmarkId::from_parameter(n_ops), &tokens, |b, tokens| {
            b.iter(|| {
                let result = parser.parse(black_box(tokens), options);
                assert!(result.accepted);
                let forest = result.forest.expect("forest should exist");
                let root = forest
                    .root(Symbol::N(grammar.start), tokens.len())
                    .expect("root should exist");
                let mut traversal = Traversal::new(&forest, root);
                let tree = traversal.next().expect("tree should exist");
                black_box(tree.to_mermaid(&grammar))
            });
        });
    }
    group.finish();
}

fn tree_to_tree_scaling(c: &mut Criterion) {
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();
    let mut group = c.benchmark_group("tree_to_tree_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    // This benchmark scales with input length. Large values are useful for
    // profiling, but they make the default suite painfully slow. Opt in via
    // `EARLEY_BENCH_TREE_TO_TREE_MAX_OPS`.
    let max_ops = bench_max_from_env("EARLEY_BENCH_TREE_TO_TREE_MAX_OPS", 128);
    for n_ops in [1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024] {
        if n_ops > max_ops {
            continue;
        }
        // Create input like "id + id + id + ..." with n_ops operators
        let mut tokens = vec![Tok::Id];
        for _ in 0..n_ops {
            tokens.push(Tok::Plus);
            tokens.push(Tok::Id);
        }

        group.bench_with_input(BenchmarkId::from_parameter(n_ops), &tokens, |b, tokens| {
            b.iter(|| {
                let result = parser.parse(black_box(tokens), options);
                assert!(result.accepted);
                let forest = result.forest.expect("forest should exist");
                let root = forest
                    .root(Symbol::N(grammar.start), tokens.len())
                    .expect("root should exist");
                let mut traversal = Traversal::new(&forest, root);
                let tree = traversal.next().expect("tree should exist");
                black_box(tree.to_tree())
            });
        });
    }
    group.finish();
}

fn arithmetic_traversal_scaling(c: &mut Criterion) {
    let grammar = arithmetic_grammar();
    let parser = Parser::new(grammar.clone());
    let options = ParseOptions::builder().return_forest(true).build();
    let mut group = c.benchmark_group("arithmetic_traversal_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for complexity in [1, 2, 4, 8, 16, 32, 64, 128] {
        // Create increasingly complex arithmetic expressions
        let mut tokens = vec![Tok::Id];
        for i in 0..complexity {
            if i % 2 == 0 {
                tokens.extend([Tok::Plus, Tok::Id]);
            } else {
                tokens.extend([Tok::Star, Tok::Id]);
            }
        }

        group.bench_with_input(
            BenchmarkId::from_parameter(complexity),
            &tokens,
            |b, tokens| {
                b.iter(|| {
                    let result = parser.parse(black_box(tokens), options);
                    assert!(result.accepted);
                    let forest = result.forest.expect("forest should exist");
                    let root = forest
                        .root(Symbol::N(grammar.start), tokens.len())
                        .expect("root should exist");
                    let traversal = Traversal::new(&forest, root);
                    for tree in traversal {
                        black_box(tree);
                    }
                });
            },
        );
    }
    group.finish();
}

fn count_vs_many_check(c: &mut Criterion) {
    let grammar = ambiguous_addition_grammar();
    let tokens = [Tok::Id, Tok::Plus, Tok::Id, Tok::Plus, Tok::Id];
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder().return_forest(true).build();

    c.bench_function("count_vs_many_check", |b| {
        b.iter_with_setup(
            || {
                let result = parser.parse(&tokens, options);
                assert!(result.accepted);
                result
                    .parse_count
                    .expect("parse count should be computed in benchmark")
            },
            |count| {
                // Benchmark the comparison operation itself
                black_box(matches!(count, ParseCount::Many))
            },
        );
    });
}

criterion_group!(
    name = benches;
    config = Criterion::default()
        .sample_size(20)
        .measurement_time(Duration::from_secs(2))
        .warm_up_time(Duration::from_secs(1));
    targets =
        parse_count_unambiguous,
        parse_count_ambiguous_scaling,
        traversal_single_tree,
        traversal_ambiguous_scaling,
        tree_to_mermaid_scaling,
        tree_to_tree_scaling,
        arithmetic_traversal_scaling,
        count_vs_many_check
);

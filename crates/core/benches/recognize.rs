#![allow(missing_docs)]
// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0
#![allow(clippy::missing_docs_in_private_items)]
#![allow(clippy::expect_used)]
//! End-to-end benchmarks for Earley parsing using `recognize()`.

use criterion::{AxisScale, BenchmarkId, Criterion, PlotConfiguration, criterion_group};
use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::parser::{ParseOptions, Parser};
use earley_parsing_core::test_util::Tok;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Duration;

/// Create a simple grammar: S → 'A'
fn simple_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    Arc::new(builder.build().expect("grammar should build"))
}

/// Create a left-recursive grammar: S → S 'A' | 'A'
fn left_recursive_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::N(s), Symbol::T(Tok::A)])
        .alt([Symbol::T(Tok::A)]);
    Arc::new(builder.build().expect("grammar should build"))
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

fn simple_terminal(c: &mut Criterion) {
    let grammar = simple_grammar();
    let tokens = [Tok::A];
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    c.bench_function("simple_terminal", |b| {
        b.iter(|| {
            let result = parser.parse(black_box(&tokens), options);
            black_box(result.accepted)
        });
    });
}

fn left_recursive_scaling(c: &mut Criterion) {
    let grammar = left_recursive_grammar();
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let mut group = c.benchmark_group("left_recursive_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for n in [1, 2, 4, 8, 16, 32, 64, 128] {
        let tokens = vec![Tok::A; n];
        group.bench_with_input(BenchmarkId::from_parameter(n), &tokens, |b, tokens| {
            b.iter(|| {
                let result = parser.parse(black_box(tokens), options);
                black_box(result.accepted)
            });
        });
    }
    group.finish();
}

fn ambiguous_addition_scaling(c: &mut Criterion) {
    let grammar = ambiguous_addition_grammar();
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let mut group = c.benchmark_group("ambiguous_addition_scaling");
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
                black_box(result.accepted)
            });
        });
    }
    group.finish();
}

fn arithmetic_expression_scaling(c: &mut Criterion) {
    let grammar = arithmetic_grammar();
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let mut group = c.benchmark_group("arithmetic_expression_scaling");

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
                    black_box(result.accepted)
                });
            },
        );
    }
    group.finish();
}

fn parentheses_balanced(c: &mut Criterion) {
    let mut builder = GrammarBuilder::new("S")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LParen), Symbol::N(s), Symbol::T(Tok::RParen)]);
    builder.rule(s).rhs(Vec::<Symbol<Tok>>::new()); // ε
    let grammar = Arc::new(builder.build().expect("grammar should build"));
    let tokens = [Tok::LParen, Tok::RParen];
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    c.bench_function("parentheses_balanced", |b| {
        b.iter(|| {
            let result = parser.parse(black_box(&tokens), options);
            black_box(result.accepted)
        });
    });
}

fn parentheses_nested_scaling(c: &mut Criterion) {
    let mut builder = GrammarBuilder::new("S")
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LParen), Symbol::N(s), Symbol::T(Tok::RParen)]);
    builder.rule(s).rhs(Vec::<Symbol<Tok>>::new()); // ε
    let grammar = Arc::new(builder.build().expect("grammar should build"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    let mut group = c.benchmark_group("parentheses_nested_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for depth in [1, 2, 4, 8, 16, 32, 64, 128] {
        // Create nested parentheses: (((...)))
        let mut tokens = Vec::with_capacity(depth * 2);
        for _ in 0..depth {
            tokens.push(Tok::LParen);
        }
        for _ in 0..depth {
            tokens.push(Tok::RParen);
        }

        group.bench_with_input(BenchmarkId::from_parameter(depth), &tokens, |b, tokens| {
            b.iter(|| {
                let result = parser.parse(black_box(tokens), options);
                black_box(result.accepted)
            });
        });
    }
    group.finish();
}

fn nullable_skip_scaling(c: &mut Criterion) {
    let mut group = c.benchmark_group("nullable_skip_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for nullable_count in [1, 2, 4, 8, 16, 32, 64, 128] {
        let mut builder = GrammarBuilder::new("S")
            .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
        let s = builder.start();
        let a = builder
            .nt("A")
            .unwrap_or_else(|error| panic!("failed to create nonterminal A: {error}"));
        let mut rhs: Vec<Symbol<Tok>> = vec![Symbol::N(a); nullable_count];
        rhs.push(Symbol::T(Tok::B));
        builder.rule(s).rhs(rhs);
        builder.rule(a).rhs(Vec::<Symbol<Tok>>::new()); // A -> ε
        let grammar = Arc::new(builder.build().expect("grammar should build"));
        let parser = Parser::new(grammar);
        let options = ParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();
        let tokens = [Tok::B];

        group.bench_with_input(
            BenchmarkId::from_parameter(nullable_count),
            &tokens,
            |b, tokens| {
                b.iter(|| {
                    let result = parser.parse(black_box(tokens), options);
                    black_box(result.accepted)
                });
            },
        );
    }

    group.finish();
}

fn waiter_index_scaling(c: &mut Criterion) {
    let mut group = c.benchmark_group("waiter_index_scaling");
    group.plot_config(PlotConfiguration::default().summary_scale(AxisScale::Logarithmic));

    for num_alternatives in [1, 2, 4, 8, 16, 32, 64] {
        let mut builder = GrammarBuilder::new("S")
            .unwrap_or_else(|error| panic!("failed to create GrammarBuilder(S): {error}"));
        let s = builder.start();
        for i in 0..num_alternatives {
            let nt = builder
                .nt(format!("N{i}"))
                .unwrap_or_else(|error| panic!("failed to create nonterminal N{i}: {error}"));
            builder.rule(s).rhs([Symbol::N(nt), Symbol::N(nt)]);
            builder.rule(nt).rhs([Symbol::T(Tok::A)]);
        }
        let grammar = Arc::new(builder.build().expect("grammar should build"));
        let parser = Parser::new(grammar);
        let options = ParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();
        let tokens = [Tok::A, Tok::A];

        group.bench_with_input(
            BenchmarkId::from_parameter(num_alternatives),
            &tokens,
            |b, tokens| {
                b.iter(|| {
                    let result = parser.parse(black_box(tokens), options);
                    black_box(result.accepted)
                });
            },
        );
    }

    group.finish();
}

criterion_group!(
    name = benches;
    config = Criterion::default()
        .sample_size(20)
        .measurement_time(Duration::from_secs(2))
        .warm_up_time(Duration::from_secs(1));
    targets =
        simple_terminal,
        left_recursive_scaling,
        ambiguous_addition_scaling,
        arithmetic_expression_scaling,
        parentheses_balanced,
        parentheses_nested_scaling,
        nullable_skip_scaling,
        waiter_index_scaling
);

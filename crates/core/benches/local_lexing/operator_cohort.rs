#![allow(clippy::expect_used)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use criterion::{BenchmarkId, Criterion};
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    KeepAll, LexConfig, Lexed, LongestThenPriority, TerminalLex,
};
use earley_parsing_core::parser::TextParseOptions;
use earley_parsing_core::{GrammarBuilder, ParseStats, Parser};
use std::fmt;
use std::hint::black_box;

use super::SelectorKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum OpTok {
    Eq,
    EqEq,
    EqEqEq,
}

impl fmt::Display for OpTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct OperatorLexer;

impl TerminalLex<OpTok> for OperatorLexer {
    fn lex_at(&mut self, kind: &OpTok, input: &str, start: usize, out: &mut Vec<Lexed<OpTok>>) {
        match kind {
            OpTok::EqEqEq => {
                if input[start..].starts_with("===") {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 3,
                    });
                }
            }
            OpTok::EqEq => {
                if input[start..].starts_with("==") {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 2,
                    });
                }
            }
            OpTok::Eq => {
                if input[start..].starts_with('=') {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 1,
                    });
                }
            }
        }
    }
}

pub(super) fn operator_cohort(c: &mut Criterion) {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([
        Symbol::T(OpTok::Eq),
        Symbol::T(OpTok::Eq),
        Symbol::T(OpTok::Eq),
    ]);

    // Ensure longer operators exist in the grammar so they can participate in the cohort.
    let unreachable = builder.nt("Unreachable").unwrap();
    builder
        .rule(unreachable)
        .rhs([Symbol::T(OpTok::EqEq)])
        .alt([Symbol::T(OpTok::EqEqEq)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        cohorts: vec![vec![OpTok::Eq, OpTok::EqEq, OpTok::EqEqEq]],
        ..LexConfig::default()
    };

    let input = "===";

    print_operator_cohort_stats(&parser, &lex, input);

    let bench_options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .collect_stats(false)
        .build();

    let mut group = c.benchmark_group("local_lexing_operator_cohort");
    for (label, selector_kind) in [
        ("LongestThenPriority", SelectorKind::LongestThenPriority),
        ("KeepAll", SelectorKind::KeepAll),
    ] {
        group.bench_with_input(
            BenchmarkId::new("parse", label),
            &selector_kind,
            |b, kind| {
                b.iter(|| {
                    black_box(run_operator_cohort_parse(
                        &parser,
                        &lex,
                        black_box(input),
                        *kind,
                        bench_options,
                    ))
                });
            },
        );
    }
    group.finish();
}

fn print_operator_cohort_stats(parser: &Parser<OpTok>, lex: &LexConfig<OpTok>, input: &str) {
    let stats_options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(false)
        .collect_stats(true)
        .build();

    for (label, selector_kind) in [
        ("LongestThenPriority", SelectorKind::LongestThenPriority),
        ("KeepAll", SelectorKind::KeepAll),
    ] {
        let (accepted, stats) =
            run_operator_cohort_parse_with_stats(parser, lex, input, selector_kind, stats_options);
        println!(
            "local_lexing_operator_cohort/{label} accepted={accepted} stats: {}",
            super::format_stats(stats)
        );
    }
}

fn run_operator_cohort_parse(
    parser: &Parser<OpTok>,
    lex: &LexConfig<OpTok>,
    input: &str,
    selector_kind: SelectorKind,
    options: TextParseOptions,
) -> bool {
    let mut lexer = OperatorLexer;
    match selector_kind {
        SelectorKind::LongestThenPriority => {
            let mut selector = LongestThenPriority;
            parser
                .parse_text_unbounded(input, &mut lexer, &mut selector, lex, options)
                .unwrap()
                .accepted
        }
        SelectorKind::KeepAll => {
            let mut selector = KeepAll;
            parser
                .parse_text_unbounded(input, &mut lexer, &mut selector, lex, options)
                .unwrap()
                .accepted
        }
        SelectorKind::AllMaximalByLength => unreachable!("not used in this bench"),
    }
}

fn run_operator_cohort_parse_with_stats(
    parser: &Parser<OpTok>,
    lex: &LexConfig<OpTok>,
    input: &str,
    selector_kind: SelectorKind,
    options: TextParseOptions,
) -> (bool, ParseStats) {
    let mut lexer = OperatorLexer;
    let result = match selector_kind {
        SelectorKind::LongestThenPriority => {
            let mut selector = LongestThenPriority;
            parser.parse_text_unbounded(input, &mut lexer, &mut selector, lex, options)
        }
        SelectorKind::KeepAll => {
            let mut selector = KeepAll;
            parser.parse_text_unbounded(input, &mut lexer, &mut selector, lex, options)
        }
        SelectorKind::AllMaximalByLength => unreachable!("not used in this bench"),
    }
    .unwrap();

    let stats = result.stats.expect("stats");
    (result.accepted, stats)
}

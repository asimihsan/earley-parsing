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
    AllMaximalByLength, LexConfig, Lexed, LongestThenPriority, TerminalLex,
};
use earley_parsing_core::parser::TextParseOptions;
use earley_parsing_core::{GrammarBuilder, Parser};
use std::fmt;
use std::hint::black_box;

use super::SelectorKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SoftTok {
    Ident,
    AwaitKw,
}

impl fmt::Display for SoftTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct SoftLexer;

impl TerminalLex<SoftTok> for SoftLexer {
    fn lex_at(&mut self, kind: &SoftTok, input: &str, start: usize, out: &mut Vec<Lexed<SoftTok>>) {
        match kind {
            SoftTok::AwaitKw => {
                if input[start..].starts_with("await") {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 5,
                    });
                }
            }
            SoftTok::Ident => {
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_lowercase() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed { kind: *kind, end });
                }
            }
        }
    }
}

pub(super) fn soft_keyword(c: &mut Criterion) {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(SoftTok::Ident)])
        .alt([Symbol::T(SoftTok::AwaitKw)]);
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        cohorts: vec![vec![SoftTok::Ident, SoftTok::AwaitKw]],
        ..LexConfig::default()
    };
    let input = "await";

    let stats_options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(false)
        .collect_stats(true)
        .build();

    {
        let mut lexer = SoftLexer;
        let mut selector = LongestThenPriority;
        let result = parser
            .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, stats_options)
            .unwrap();
        assert!(result.accepted);
        let stats = result.stats.expect("stats");
        println!(
            "local_lexing_soft_keyword/LongestThenPriority stats: {}",
            super::format_stats(stats)
        );
    }

    {
        let mut lexer = SoftLexer;
        let mut selector = AllMaximalByLength;
        let result = parser
            .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, stats_options)
            .unwrap();
        assert!(result.accepted);
        let stats = result.stats.expect("stats");
        println!(
            "local_lexing_soft_keyword/AllMaximalByLength stats: {}",
            super::format_stats(stats)
        );
    }

    let bench_options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .collect_stats(false)
        .build();

    let mut group = c.benchmark_group("local_lexing_soft_keyword");
    for (label, selector_kind) in [
        ("LongestThenPriority", SelectorKind::LongestThenPriority),
        ("AllMaximalByLength", SelectorKind::AllMaximalByLength),
    ] {
        group.bench_with_input(
            BenchmarkId::new("parse", label),
            &selector_kind,
            |b, kind| {
                b.iter(|| {
                    let mut lexer = SoftLexer;
                    match kind {
                        SelectorKind::LongestThenPriority => {
                            let mut selector = LongestThenPriority;
                            black_box(
                                parser
                                    .parse_text_unbounded(
                                        black_box(input),
                                        &mut lexer,
                                        &mut selector,
                                        &lex,
                                        bench_options,
                                    )
                                    .unwrap()
                                    .accepted,
                            )
                        }
                        SelectorKind::AllMaximalByLength => {
                            let mut selector = AllMaximalByLength;
                            black_box(
                                parser
                                    .parse_text_unbounded(
                                        black_box(input),
                                        &mut lexer,
                                        &mut selector,
                                        &lex,
                                        bench_options,
                                    )
                                    .unwrap()
                                    .accepted,
                            )
                        }
                        SelectorKind::KeepAll => unreachable!("not used in this bench"),
                    }
                });
            },
        );
    }
    group.finish();
}

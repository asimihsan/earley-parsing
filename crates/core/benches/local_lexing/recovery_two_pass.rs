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
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
use earley_parsing_core::parser::{TextParseMode, TextParseOptions};
use earley_parsing_core::{GrammarBuilder, Parser};
use std::fmt;
use std::hint::black_box;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RecTok {
    Ident,
    Semi,
    MissingSemi,
}

impl fmt::Display for RecTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct RecoveryLexer;

impl TerminalLex<RecTok> for RecoveryLexer {
    fn lex_at(&mut self, kind: &RecTok, input: &str, start: usize, out: &mut Vec<Lexed<RecTok>>) {
        match kind {
            RecTok::Ident => {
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
            RecTok::Semi => {
                if input[start..].starts_with(';') {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 1,
                    });
                }
            }
            RecTok::MissingSemi => {
                // Recovery-only ε token: "pretend a semicolon was here".
                out.push(Lexed {
                    kind: *kind,
                    end: start,
                });
            }
        }
    }
}

pub(super) fn recovery_two_pass(c: &mut Criterion) {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(RecTok::Ident), Symbol::T(RecTok::Semi)])
        .alt([Symbol::T(RecTok::Ident), Symbol::T(RecTok::MissingSemi)]);
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        error_terminals: vec![RecTok::MissingSemi],
        ..LexConfig::default()
    };

    let input = "value"; // missing ';'

    for (label, mode) in [
        ("Strict", TextParseMode::Strict),
        ("RecoveryEnabled", TextParseMode::RecoveryEnabled),
    ] {
        let mut lexer = RecoveryLexer;
        let mut selector = LongestThenPriority;
        let options = TextParseOptions::builder()
            .mode(mode)
            .return_forest(true)
            .compute_parse_count(false)
            .collect_stats(true)
            .build();
        let result = parser
            .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
            .unwrap();
        let stats = result.stats.expect("stats");
        println!(
            "local_lexing_recovery_two_pass/{label} accepted={} stats: {}",
            result.accepted,
            super::format_stats(stats)
        );
    }

    let mut group = c.benchmark_group("local_lexing_recovery_two_pass");
    for (label, mode) in [
        ("Strict", TextParseMode::Strict),
        ("RecoveryEnabled", TextParseMode::RecoveryEnabled),
    ] {
        group.bench_with_input(BenchmarkId::new("parse", label), &mode, |b, &mode| {
            b.iter(|| {
                let mut lexer = RecoveryLexer;
                let mut selector = LongestThenPriority;
                let options = TextParseOptions::builder()
                    .mode(mode)
                    .return_forest(false)
                    .compute_parse_count(false)
                    .collect_stats(false)
                    .build();
                black_box(
                    parser
                        .parse_text_unbounded(
                            black_box(input),
                            &mut lexer,
                            &mut selector,
                            &lex,
                            options,
                        )
                        .unwrap()
                        .accepted,
                )
            });
        });
    }
    group.finish();
}

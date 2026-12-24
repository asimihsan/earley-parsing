// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Phase 4 local-lexing regression tests: instrumentation + caps.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    KeepAll, LexConfig, Lexed, LongestThenPriority, TerminalLex, TextLimitKind, TextParseError,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    A,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct OneCharLexer;

impl TerminalLex<Tok> for OneCharLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        if matches!(kind, Tok::A) && input[start..].starts_with('a') {
            out.push(Lexed {
                kind: Tok::A,
                end: start + 1,
            });
        }
    }
}

#[test]
fn long_input_few_tokens_does_not_allocate_dense_chart() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let input = "a".repeat(1_000_000);
    let lex = LexConfig::default();
    let mut lexer = OneCharLexer;
    let mut selector = LongestThenPriority;
    let options = TextParseOptions::builder()
        .collect_stats(true)
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let result = parser
        .parse_text_unbounded(&input, &mut lexer, &mut selector, &lex, options)
        .unwrap();
    let stats = result.stats.expect("stats");
    let text = stats.text().expect("text stats");

    assert!(
        text.active_positions <= 3,
        "sparse chart should only allocate positions it reaches; got {}",
        text.active_positions
    );
    assert_eq!(text.lex_calls, 1, "only the first position should be lexed");
}

#[derive(Debug, Default)]
struct ManyCandidateLexer;

impl TerminalLex<Tok> for ManyCandidateLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        if !matches!(kind, Tok::A) {
            return;
        }

        let max_end = (start + 5).min(input.len());
        for end in (start + 1)..=max_end {
            out.push(Lexed { kind: Tok::A, end });
        }
    }
}

#[test]
fn per_position_token_cap_triggers_deterministically_under_keep_all() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig::default();
    let mut lexer = ManyCandidateLexer;
    let mut selector = KeepAll;
    let options = TextParseOptions::builder()
        .max_tokens_per_position(3)
        .build();

    let err = parser
        .parse_text_unbounded("aaaaa", &mut lexer, &mut selector, &lex, options)
        .unwrap_err();

    assert_eq!(
        err,
        TextParseError::LimitsExceeded {
            limit: TextLimitKind::TokensPerPosition,
            observed: 4,
            max: 3,
            position: Some(0),
        }
    );
}

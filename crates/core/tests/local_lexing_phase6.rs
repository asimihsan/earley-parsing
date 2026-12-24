// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Phase 6 local-lexing regression tests: ε tokens + recovery (two-pass).

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
use earley_parsing_core::{GrammarBuilder, Parser, Span, TextParseMode, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Ident,
    Semi,
    MissingSemi,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct MissingSemiLexer;

impl TerminalLex<Tok> for MissingSemiLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::Ident => {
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
            Tok::Semi => {
                if input[start..].starts_with(';') {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 1,
                    });
                }
            }
            Tok::MissingSemi => {
                // Recovery-only ε token: "pretend a semicolon was here".
                out.push(Lexed {
                    kind: *kind,
                    end: start,
                });
            }
        }
    }
}

#[test]
fn recovery_missing_semicolon_is_two_pass_and_produces_epsilon_leaf() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();

    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Ident), Symbol::T(Tok::Semi)])
        .alt([Symbol::T(Tok::Ident), Symbol::T(Tok::MissingSemi)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        error_terminals: vec![Tok::MissingSemi],
        ..LexConfig::default()
    };

    let mut lexer = MissingSemiLexer;
    let mut selector = LongestThenPriority;

    let input = "value";

    let strict = TextParseOptions::builder()
        .mode(TextParseMode::Strict)
        .build();
    let strict_result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, strict)
        .unwrap();
    assert!(
        !strict_result.accepted,
        "Strict mode must reject missing semicolon (no ε/error-tier)"
    );

    let recovery = TextParseOptions::builder()
        .mode(TextParseMode::RecoveryEnabled)
        .build();
    let recovery_result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, recovery)
        .unwrap();
    assert!(recovery_result.accepted, "recovery pass should accept");

    let forest = recovery_result
        .forest
        .expect("forest should be returned by default");
    let pos = input.len();
    assert!(
        forest
            .root_span(Symbol::T(Tok::MissingSemi), Span::new(pos, pos))
            .is_some(),
        "expected explicit MissingSemi ε terminal leaf at [{pos},{pos})"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum EpsTok {
    Eps,
}

impl fmt::Display for EpsTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct EpsLexer;

impl TerminalLex<EpsTok> for EpsLexer {
    fn lex_at(&mut self, kind: &EpsTok, _input: &str, start: usize, out: &mut Vec<Lexed<EpsTok>>) {
        match kind {
            EpsTok::Eps => out.push(Lexed {
                kind: EpsTok::Eps,
                end: start,
            }),
        }
    }
}

#[test]
fn epsilon_tokens_terminate_and_stats_are_bounded() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();

    // A small grammar that would loop forever without ε token dedup / a correct fixpoint:
    // S -> Eps
    // S -> Eps S
    builder
        .rule(s)
        .rhs([Symbol::T(EpsTok::Eps)])
        .alt([Symbol::T(EpsTok::Eps), Symbol::N(s)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        error_terminals: vec![EpsTok::Eps],
        ..LexConfig::default()
    };

    let mut lexer = EpsLexer;
    let mut selector = LongestThenPriority;

    let options = TextParseOptions::builder()
        .mode(TextParseMode::RecoveryEnabled)
        .collect_stats(true)
        .build();

    let result = parser
        .parse_text_unbounded("", &mut lexer, &mut selector, &lex, options)
        .unwrap();

    assert!(
        result.accepted,
        "expected ε-recovery parse to accept empty input"
    );

    let stats = result.stats.expect("stats");
    let earley_parsing_core::ParseStatsMode::Text(text) = stats.mode else {
        panic!("expected text-mode stats");
    };

    assert!(
        text.tokens_admitted_total <= 3,
        "ε token admission should be deduped and bounded"
    );
    assert!(
        stats.total_items <= 200,
        "driver fixpoint should terminate with bounded item growth"
    );
}

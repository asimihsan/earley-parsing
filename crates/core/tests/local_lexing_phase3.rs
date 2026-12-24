// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Phase 3 local-lexing regression tests: lexical ambiguity + selectors.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    AllMaximalByLength, KeepAll, LexConfig, Lexed, LongestThenPriority, TerminalLex,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    // Soft keyword cohort.
    Ident,
    AwaitKw,
    // Operator cohort.
    Eq,
    EqEq,
    EqEqEq,
    // Tokenization ambiguity.
    A,
    AA,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct SoftKeywordLexer;

impl TerminalLex<Tok> for SoftKeywordLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::AwaitKw => {
                if input[start..].starts_with("await") {
                    out.push(Lexed {
                        kind: Tok::AwaitKw,
                        end: start + 5,
                    });
                }
            }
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
                    out.push(Lexed {
                        kind: Tok::Ident,
                        end,
                    });
                }
            }
            _ => {}
        }
    }
}

#[test]
fn soft_keyword_ambiguity_is_preserved_when_grammar_allows_it() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Ident)])
        .alt([Symbol::T(Tok::AwaitKw)]);
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        global: vec![],
        cohorts: vec![vec![Tok::Ident, Tok::AwaitKw]],
        priorities: vec![],
        ..LexConfig::default()
    };

    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    let mut lexer = SoftKeywordLexer;
    let mut selector = AllMaximalByLength;

    let result = parser
        .parse_text_unbounded("await", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(result.accepted);
    assert_eq!(
        result.parse_count.expect("parse_count"),
        ParseCount::Many,
        "both Ident and AwaitKw should be admitted at the same span"
    );
}

#[test]
fn soft_keyword_ambiguity_is_eliminated_by_grammar_context() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::AwaitKw)]);

    // Ensure Ident is present in the grammar so it can participate in cohorts.
    let u = builder.nt("Unreachable").unwrap();
    builder.rule(u).rhs([Symbol::T(Tok::Ident)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        global: vec![],
        cohorts: vec![vec![Tok::Ident, Tok::AwaitKw]],
        priorities: vec![],
        ..LexConfig::default()
    };

    let options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(true)
        .build();
    let mut lexer = SoftKeywordLexer;
    let mut selector = AllMaximalByLength;

    let result = parser
        .parse_text_unbounded("await", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(result.accepted);
    assert_eq!(
        result.parse_count.expect("parse_count"),
        ParseCount::One,
        "even if Ident is admitted, grammar only accepts AwaitKw"
    );
}

#[derive(Debug, Default)]
struct OperatorLexer;

impl TerminalLex<Tok> for OperatorLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::EqEqEq => {
                if input[start..].starts_with("===") {
                    out.push(Lexed {
                        kind: Tok::EqEqEq,
                        end: start + 3,
                    });
                }
            }
            Tok::EqEq => {
                if input[start..].starts_with("==") {
                    out.push(Lexed {
                        kind: Tok::EqEq,
                        end: start + 2,
                    });
                }
            }
            Tok::Eq if input[start..].starts_with('=') => {
                out.push(Lexed {
                    kind: Tok::Eq,
                    end: start + 1,
                });
            }
            _ => {}
        }
    }
}

#[test]
fn longest_match_within_a_cohort_prefers_triple_equals() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Eq), Symbol::T(Tok::Eq), Symbol::T(Tok::Eq)]);

    // Ensure the longer operators are present so they can participate in the cohort.
    let u = builder.nt("Unreachable").unwrap();
    builder
        .rule(u)
        .rhs([Symbol::T(Tok::EqEq)])
        .alt([Symbol::T(Tok::EqEqEq)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        global: vec![],
        cohorts: vec![vec![Tok::Eq, Tok::EqEq, Tok::EqEqEq]],
        priorities: vec![],
        ..LexConfig::default()
    };

    let options = TextParseOptions::default();
    let mut lexer = OperatorLexer;
    let mut selector = LongestThenPriority;

    let result = parser
        .parse_text_unbounded("===", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(
        !result.accepted,
        "maximal munch within cohort should pick EqEqEq, making Eq Eq Eq grammar reject"
    );
}

#[derive(Debug, Default)]
struct AALexer;

impl TerminalLex<Tok> for AALexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::AA => {
                if input[start..].starts_with("aa") {
                    out.push(Lexed {
                        kind: Tok::AA,
                        end: start + 2,
                    });
                }
            }
            Tok::A if input[start..].starts_with('a') => {
                out.push(Lexed {
                    kind: Tok::A,
                    end: start + 1,
                });
            }
            _ => {}
        }
    }
}

#[test]
fn keep_all_allows_multiple_tokenizations_to_produce_multiple_parses() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::AA)])
        .alt([Symbol::T(Tok::A), Symbol::T(Tok::A)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig::default();
    let options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(true)
        .build();

    let mut lexer = AALexer;
    let mut selector = KeepAll;

    let result = parser
        .parse_text_unbounded("aa", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(result.accepted);
    assert_eq!(
        result.parse_count.expect("parse_count"),
        ParseCount::Many,
        "KeepAll should admit both AA and A, allowing AA vs A A tokenizations"
    );
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Phase 1 (Strict) local-lexing regression tests.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Ab,
    C,
    Ident,
    IfKw,
    Eq,
    EqEq,
    Unused1,
    Unused2,
    Unused3,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

struct LiteralLexer;

impl TerminalLex<Tok> for LiteralLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::Ab => {
                if input[start..].starts_with("ab") {
                    out.push(Lexed {
                        kind: Tok::Ab,
                        end: start + 2,
                    });
                }
            }
            Tok::C if input[start..].starts_with('c') => {
                out.push(Lexed {
                    kind: Tok::C,
                    end: start + 1,
                });
            }
            _ => {}
        }
    }
}

struct KeywordLexer;

impl TerminalLex<Tok> for KeywordLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::IfKw => {
                if input[start..].starts_with("if") {
                    out.push(Lexed {
                        kind: Tok::IfKw,
                        end: start + 2,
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

struct OperatorLexer;

impl TerminalLex<Tok> for OperatorLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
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
fn variable_length_literal_terminals_accept_reject() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Ab), Symbol::T(Tok::C)]);
    let grammar = builder.build().unwrap();

    let parser = Parser::new(grammar);
    let options = TextParseOptions::default();
    let lex = LexConfig::default();
    let mut selector = LongestThenPriority;
    let mut lexer = LiteralLexer;

    assert!(
        parser
            .parse_text_unbounded("abc", &mut lexer, &mut selector, &lex, options)
            .unwrap()
            .accepted
    );

    assert!(
        !parser
            .parse_text_unbounded("ab", &mut lexer, &mut selector, &lex, options)
            .unwrap()
            .accepted
    );

    assert!(
        !parser
            .parse_text_unbounded("abbc", &mut lexer, &mut selector, &lex, options)
            .unwrap()
            .accepted
    );
}

#[test]
fn reserved_keyword_regression_rejects_keyword_as_identifier() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Ident)]);

    // Include the keyword terminal in the grammar so it can be referenced by LexConfig.
    let unreachable = builder.nt("Unreachable").unwrap();
    builder.rule(unreachable).rhs([Symbol::T(Tok::IfKw)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        global: vec![],
        cohorts: vec![vec![Tok::Ident, Tok::IfKw]],
        priorities: vec![(Tok::IfKw, 10), (Tok::Ident, 0)],
        ..LexConfig::default()
    };

    let options = TextParseOptions::default();
    let mut selector = LongestThenPriority;
    let mut lexer = KeywordLexer;

    let result = parser
        .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(
        !result.accepted,
        "reserved keyword should not be accepted as Ident under Strict local-lexing semantics"
    );
}

#[test]
fn operator_family_splitting_regression_rejects_eq_eq_as_eq_eq() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Eq), Symbol::T(Tok::Eq)]);

    // Include the longer operator in the grammar so it can be referenced by LexConfig.
    let unreachable = builder.nt("Unreachable").unwrap();
    builder.rule(unreachable).rhs([Symbol::T(Tok::EqEq)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        global: vec![],
        cohorts: vec![vec![Tok::Eq, Tok::EqEq]],
        priorities: vec![],
        ..LexConfig::default()
    };

    let options = TextParseOptions::default();
    let mut selector = LongestThenPriority;
    let mut lexer = OperatorLexer;

    let result = parser
        .parse_text_unbounded("==", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(
        !result.accepted,
        "maximal munch within cohort should pick EqEq, making Eq Eq grammar reject"
    );
}

#[derive(Debug, Default)]
struct CountingLexer {
    counts: HashMap<Tok, usize>,
}

impl CountingLexer {
    fn count(&self, kind: Tok) -> usize {
        *self.counts.get(&kind).unwrap_or(&0)
    }
}

impl TerminalLex<Tok> for CountingLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        *self.counts.entry(*kind).or_insert(0) += 1;

        match kind {
            Tok::IfKw => {
                if input[start..].starts_with("if") {
                    out.push(Lexed {
                        kind: Tok::IfKw,
                        end: start + 2,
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
            // Unused terminals intentionally match nothing.
            _ => {}
        }
    }
}

#[test]
fn dont_lex_what_you_dont_need_is_bounded_by_demanded_plus_cohort_expansion() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Ident)]);

    // Add a bunch of terminals to the grammar that are unreachable from the start, but still
    // present in the grammar so a buggy driver could accidentally lex them.
    let u = builder.nt("Unreachable").unwrap();
    builder
        .rule(u)
        .rhs([Symbol::T(Tok::IfKw)])
        .alt([Symbol::T(Tok::Unused1)])
        .alt([Symbol::T(Tok::Unused2)])
        .alt([Symbol::T(Tok::Unused3)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let options = TextParseOptions::default();
    let lex = LexConfig {
        global: vec![],
        cohorts: vec![vec![Tok::Ident, Tok::IfKw]],
        priorities: vec![(Tok::IfKw, 10), (Tok::Ident, 0)],
        ..LexConfig::default()
    };
    let mut selector = LongestThenPriority;
    let mut lexer = CountingLexer::default();

    let result = parser
        .parse_text_unbounded("foo", &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(result.accepted);

    // The driver should only lex the demanded terminal (Ident), plus its cohort peer (IfKw),
    // and should not ask for unrelated terminals.
    assert_eq!(lexer.count(Tok::Ident), 1);
    assert_eq!(lexer.count(Tok::IfKw), 1);
    assert_eq!(lexer.count(Tok::Unused1), 0);
    assert_eq!(lexer.count(Tok::Unused2), 0);
    assert_eq!(lexer.count(Tok::Unused3), 0);
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Phase 5 local-lexing regression tests: trivia canonicalization + cohorts interplay.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    LexConfig, Lexed, LongestThenPriority, TerminalLex, TriviaConfig, TriviaMode,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    // JSON-ish test.
    LBrace,
    RBrace,
    Ws,

    // Comment opener cohort test.
    Ident,
    Slash,
    LineComment,
    BlockCommentStart,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct WsLexer;

impl TerminalLex<Tok> for WsLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::LBrace => {
                if input[start..].starts_with('{') {
                    out.push(Lexed {
                        kind: Tok::LBrace,
                        end: start + 1,
                    });
                }
            }
            Tok::RBrace => {
                if input[start..].starts_with('}') {
                    out.push(Lexed {
                        kind: Tok::RBrace,
                        end: start + 1,
                    });
                }
            }
            Tok::Ws => {
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_whitespace() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed { kind: Tok::Ws, end });
                }
            }
            _ => {}
        }
    }
}

#[test]
fn jsonish_whitespace_is_skipped_via_canonical_positions() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LBrace), Symbol::T(Tok::RBrace)]);

    // Note: Tok::Ws does NOT appear in the grammar; it is declared only via trivia config.
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        trivia: TriviaConfig {
            mode: TriviaMode::Canonicalize,
            terminals: vec![Tok::Ws],
        },
        ..LexConfig::default()
    };

    let mut lexer = WsLexer;
    let mut selector = LongestThenPriority;
    let options = TextParseOptions::default();

    for input in ["{}", "{ }", " { } ", "\n{\t}\n", " \r\n{ \n }\t"] {
        let result = parser
            .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(result.accepted, "expected input to parse: {input:?}");
    }
}

#[derive(Debug, Default)]
struct CommentCountingLexer {
    counts: HashMap<Tok, usize>,
}

impl CommentCountingLexer {
    fn count(&self, kind: Tok) -> usize {
        *self.counts.get(&kind).unwrap_or(&0)
    }
}

impl TerminalLex<Tok> for CommentCountingLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        *self.counts.entry(*kind).or_insert(0) += 1;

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
                    out.push(Lexed {
                        kind: Tok::Ident,
                        end,
                    });
                }
            }
            Tok::Slash => {
                if input[start..].starts_with('/') {
                    out.push(Lexed {
                        kind: Tok::Slash,
                        end: start + 1,
                    });
                }
            }
            Tok::LineComment => {
                if input[start..].starts_with("//") {
                    let mut end = start + 2;
                    for b in input.as_bytes()[end..].iter().copied() {
                        if b == b'\n' {
                            break;
                        }
                        end += 1;
                    }
                    out.push(Lexed {
                        kind: Tok::LineComment,
                        end,
                    });
                }
            }
            Tok::BlockCommentStart => {
                if input[start..].starts_with("/*") {
                    out.push(Lexed {
                        kind: Tok::BlockCommentStart,
                        end: start + 2,
                    });
                }
            }
            Tok::Ws => {
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_whitespace() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed { kind: Tok::Ws, end });
                }
            }
            _ => {}
        }
    }
}

#[test]
fn comment_opener_cohort_is_considered_during_trivia_canonicalization() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Ident)]);

    // Ensure `Slash` is present in the grammar so it can participate in cohorts.
    // (The comment tokens and whitespace are trivia-only and should not need to appear.)
    let u = builder.nt("Unreachable").unwrap();
    builder.rule(u).rhs([Symbol::T(Tok::Slash)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        cohorts: vec![vec![Tok::Slash, Tok::LineComment, Tok::BlockCommentStart]],
        trivia: TriviaConfig {
            mode: TriviaMode::Canonicalize,
            terminals: vec![Tok::Ws, Tok::LineComment, Tok::BlockCommentStart],
        },
        ..LexConfig::default()
    };

    let mut lexer = CommentCountingLexer::default();
    let mut selector = LongestThenPriority;
    let options = TextParseOptions::default();

    let input = "//comment\nvalue";
    let result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
        .unwrap();

    assert!(result.accepted, "expected input to parse: {input:?}");
    assert!(
        lexer.count(Tok::Slash) > 0,
        "cohort expansion during canonicalization should cause `Slash` to be considered at the comment opener"
    );
}

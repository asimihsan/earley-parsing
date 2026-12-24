// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Track A layout transform regression test.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::grammar::transform::{LayoutTransformOptions, inject_layout};
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    LBrace,
    RBrace,
    Ws,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct Lexer;

impl TerminalLex<Tok> for Lexer {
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
        }
    }
}

#[test]
fn layout_transform_makes_trivia_grammar_visible_without_manual_threading() {
    // A tiny "no layout" grammar: S -> "{" "}".
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LBrace), Symbol::T(Tok::RBrace)]);
    let grammar = builder.build().unwrap();

    // Without Track A or Track B, whitespace breaks parsing.
    let parser_no_layout = Parser::new(grammar.clone());
    let mut lexer = Lexer;
    let mut selector = LongestThenPriority;
    let options = TextParseOptions::default();
    let lex = LexConfig::<Tok>::default();
    assert!(
        !parser_no_layout
            .parse_text_unbounded(" { } ", &mut lexer, &mut selector, &lex, options)
            .unwrap()
            .accepted
    );

    // Apply Track A: inject Layout between symbols and around the start symbol.
    let grammar_with_layout = inject_layout(
        &grammar,
        &[Tok::Ws],
        LayoutTransformOptions {
            layout_name: "Layout".to_string(),
            wrap_start: true,
        },
    )
    .unwrap();

    let parser = Parser::new(grammar_with_layout);
    let mut lexer = Lexer;
    let mut selector = LongestThenPriority;

    for input in ["{}", "{ }", " { } ", "\n{\t}\n", " \r\n{ \n }\t"] {
        let result = parser
            .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(result.accepted, "expected input to parse: {input:?}");
    }
}

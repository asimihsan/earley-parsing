// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! CST extraction tests for text parsing with local lexing.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::cst::{CstNode, CstOptions};
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
use earley_parsing_core::{GrammarBuilder, Parser, Span, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Heart,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct HeartLexer;

impl TerminalLex<Tok> for HeartLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::Heart => {
                let lit = "💖";
                if input[start..].starts_with(lit) {
                    out.push(Lexed {
                        kind: Tok::Heart,
                        end: start + lit.len(),
                    });
                }
            }
        }
    }
}

#[test]
fn text_mode_cst_terminal_has_multi_byte_input_span_and_lexeme() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Heart)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let input = "💖";
    let mut lexer = HeartLexer;
    let mut selector = LongestThenPriority;
    let lex = LexConfig::default();

    let result = parser
        .parse_text_unbounded(
            input,
            &mut lexer,
            &mut selector,
            &lex,
            TextParseOptions::default(),
        )
        .unwrap();
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), input, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        input_span,
        children,
        ..
    } = cst
    else {
        panic!("expected NonTerminal root");
    };

    let expected_span = Span::new(0, input.len());
    assert_eq!(
        input_span, expected_span,
        "root span should cover whole input"
    );
    assert_eq!(children.len(), 1, "S -> Heart should have 1 child");

    let CstNode::Terminal {
        kind,
        input_span,
        source_span,
        lexeme,
    } = &children[0]
    else {
        panic!("expected terminal child");
    };

    assert_eq!(*kind, Tok::Heart);
    assert_eq!(*input_span, expected_span);
    assert_eq!(*source_span, Some(expected_span));
    assert_eq!(lexeme.as_deref(), Some("💖"));

    let forest = result.forest.expect("forest");
    assert!(
        forest
            .root_span(Symbol::N(parser.grammar().start), expected_span)
            .is_some(),
        "expected forest root to be indexed by byte span"
    );
}

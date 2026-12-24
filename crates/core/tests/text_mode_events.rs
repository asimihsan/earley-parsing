// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]
#![cfg(feature = "events")]

use earley_parsing_core::event::StepKind;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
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
struct SimpleLexer;

impl TerminalLex<Tok> for SimpleLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        if start > input.len() || !input.is_char_boundary(start) {
            return;
        }

        match kind {
            Tok::A => {
                if input[start..].starts_with('a') {
                    out.push(Lexed {
                        kind: Tok::A,
                        end: start + 1,
                    });
                }
            }
        }
    }
}

fn simple_parser() -> Parser<Tok> {
    let mut builder = match GrammarBuilder::new("S") {
        Ok(builder) => builder,
        Err(err) => panic!("GrammarBuilder::new failed: {err}"),
    };
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    let grammar = match builder.build() {
        Ok(grammar) => grammar,
        Err(err) => panic!("GrammarBuilder::build failed: {err}"),
    };
    Parser::new(grammar)
}

#[test]
fn parse_text_can_capture_events() {
    let parser = simple_parser();
    let mut lexer = SimpleLexer;
    let mut selector = LongestThenPriority;
    let lex = LexConfig::default();

    let options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .capture_events(true)
        .build();

    let result = match parser.parse_text_unbounded("a", &mut lexer, &mut selector, &lex, options) {
        Ok(result) => result,
        Err(err) => panic!("parse_text failed: {err}"),
    };
    assert!(result.accepted);

    let Some(events) = result.events else {
        panic!("expected events");
    };
    assert!(!events.is_empty());
    assert!(events.iter().any(|e| e.kind == StepKind::Start));
    assert!(events.iter().any(|e| e.kind == StepKind::Scan));
    assert!(events.iter().any(|e| e.kind == StepKind::Done));
}

#[test]
fn parse_text_can_return_trace() {
    let parser = simple_parser();
    let mut lexer = SimpleLexer;
    let mut selector = LongestThenPriority;
    let lex = LexConfig::default();

    let options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .return_trace(true)
        .build();

    let result = match parser.parse_text_unbounded("a", &mut lexer, &mut selector, &lex, options) {
        Ok(result) => result,
        Err(err) => panic!("parse_text failed: {err}"),
    };
    assert!(result.accepted);
    assert!(result.trace.is_some(), "expected trace");

    // Returning trace implies capturing the underlying events.
    assert!(result.events.is_some());
}

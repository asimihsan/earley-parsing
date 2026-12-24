// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Integration tests for parse error diagnostics.

#![allow(clippy::expect_used, clippy::unwrap_used)]
#![allow(missing_docs)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{GrammarBuilder, LexToken, ParseOptions, Parser, Span};

#[test]
fn parse_error_reports_expected_for_raw_tokens() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::A)])
        .alt([Symbol::T(Tok::B)]);
    let grammar = builder.build().unwrap();

    let parser = Parser::new(grammar);
    let result = parser.parse(&[Tok::C], ParseOptions::default());
    assert!(!result.accepted);

    let error = result.error.expect("expected parse error");
    assert_eq!(error.position, 0);
    assert_eq!(error.unexpected, Some(Tok::C));
    assert_eq!(error.span, None);
    assert_eq!(error.lexeme, None);
    assert_eq!(error.expected(), &[Tok::A, Tok::B]);
}

#[test]
fn parse_error_reports_span_and_lexeme_for_lex_tokens() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Id)]);
    let grammar = builder.build().unwrap();

    let parser = Parser::new(grammar);
    let tokens = [LexToken::new(Tok::Plus, Span::new(5, 6), "+")];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(!result.accepted);

    let error = result.error.expect("expected parse error");
    assert_eq!(error.position, 0);
    assert_eq!(error.span, Some(Span::new(5, 6)));
    assert_eq!(error.lexeme.as_deref(), Some("+"));
    assert_eq!(error.unexpected, Some(Tok::Plus));
    assert_eq!(error.expected(), &[Tok::Id]);

    let message = error.to_string();
    assert!(message.contains("5..6"));
    assert!(message.contains('+'));
}

#[test]
fn token_and_text_rejections_keep_both_production_origins_for_one_terminal() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let root = builder.start();
    let left = builder.nt("left").unwrap();
    let right = builder.nt("right").unwrap();
    builder
        .rule(root)
        .rhs([Symbol::N(left)])
        .alt([Symbol::N(right)]);
    builder.rule(left).rhs([Symbol::T(Tok::A)]);
    builder.rule(right).rhs([Symbol::T(Tok::A)]);
    let parser = Parser::new(builder.build().unwrap());

    let token_error = parser
        .parse(&[Tok::C], ParseOptions::default())
        .error
        .unwrap();
    let text_error = parser
        .parse_text_unbounded(
            "",
            &mut ALexer,
            &mut earley_parsing_core::KeepAll,
            &earley_parsing_core::LexConfig::default(),
            earley_parsing_core::TextParseOptions::builder().build(),
        )
        .unwrap()
        .error
        .unwrap();
    assert_eq!(token_error.expected(), &[Tok::A]);
    assert_eq!(text_error.expected(), token_error.expected());
    assert_eq!(
        text_error.expected_origins(),
        token_error.expected_origins()
    );
    assert_eq!(
        text_error
            .expected_origins()
            .iter()
            .map(|origin| (origin.kind, origin.nonterminal, origin.slot))
            .collect::<Vec<_>>(),
        [(Tok::A, left, 0), (Tok::A, right, 0)]
    );
}

#[test]
fn both_drivers_deduplicate_repeated_activations_at_nonzero_slots() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let root = builder.start();
    let prefix = builder.nt("prefix").unwrap();
    let tail = builder.nt("tail").unwrap();
    builder.rule(root).rhs([Symbol::N(prefix), Symbol::N(tail)]);
    builder.rule(prefix).rhs([]).alt([Symbol::T(Tok::A)]);
    builder
        .rule(tail)
        .rhs([Symbol::N(prefix), Symbol::T(Tok::A), Symbol::T(Tok::A)]);
    let grammar = builder.build().unwrap();
    let consuming_prefix = grammar.prods_by_lhs[&prefix]
        .iter()
        .copied()
        .find(|&index| grammar.productions[index].rhs == [Symbol::T(Tok::A)])
        .expect("consuming prefix production");
    let tail_index = grammar.prods_by_lhs[&tail][0];
    let parser = Parser::new(grammar);
    let token_error = parser
        .parse(&[Tok::A, Tok::C], ParseOptions::default())
        .error
        .unwrap();
    let text_error = parser
        .parse_text_unbounded(
            "a",
            &mut ALexer,
            &mut earley_parsing_core::KeepAll,
            &earley_parsing_core::LexConfig::default(),
            earley_parsing_core::TextParseOptions::builder().build(),
        )
        .unwrap()
        .error
        .unwrap();
    assert_eq!(token_error.position, 1);
    assert_eq!(text_error.position, 1);
    assert_eq!(text_error.expected(), &[Tok::A]);
    assert_eq!(
        text_error.expected_origins(),
        token_error.expected_origins()
    );
    assert_eq!(
        text_error
            .expected_origins()
            .iter()
            .map(|origin| (
                origin.kind,
                origin.nonterminal,
                origin.production,
                origin.slot
            ))
            .collect::<Vec<_>>(),
        [
            (Tok::A, prefix, consuming_prefix, 0),
            (Tok::A, tail, tail_index, 1),
            (Tok::A, tail, tail_index, 2),
        ]
    );
}

struct ALexer;

impl earley_parsing_core::TerminalLex<Tok> for ALexer {
    fn lex_at(
        &mut self,
        kind: &Tok,
        input: &str,
        start: usize,
        out: &mut Vec<earley_parsing_core::Lexed<Tok>>,
    ) {
        if *kind == Tok::A && input[start..].starts_with('a') {
            out.push(earley_parsing_core::Lexed {
                kind: Tok::A,
                end: start + 1,
            });
        }
    }
}

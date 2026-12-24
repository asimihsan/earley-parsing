// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSON CST verification tests.

use earley_parsing_core::Span;
use earley_parsing_core::cst::{CstNode, CstOptions, TokenSpanSource};
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_grammars::json::{grammar_builder, lex};

#[test]
fn json_cst_root_and_terminals_match_tokens() {
    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = Parser::new(grammar);

    // Keep this input small but representative (object + array + literals).
    let input = r#"{"a":[true,false,null,123,"x"]}"#;
    let tokens = lex(input);
    assert!(!tokens.is_empty(), "lexer should produce tokens");

    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(false)
        .build();
    let result = parser.parse(&tokens, options);
    assert!(result.accepted, "JSON input should be accepted");

    let source = TokenSpanSource::new(&tokens, input);
    let cst = result
        .cst(parser.grammar(), &source, CstOptions::default())
        .unwrap_or_else(|error| panic!("cst extraction failed: {error}"));

    // Root must be the grammar start symbol and cover all tokens.
    let (root_symbol, root_span) = match &cst {
        CstNode::NonTerminal {
            symbol, input_span, ..
        } => (*symbol, *input_span),
        other => panic!("expected non-terminal root, got {other:?}"),
    };
    assert_eq!(root_symbol, parser.grammar().start);
    assert_eq!(root_span, Span::new(0, tokens.len()));

    // Terminal leaves must correspond 1:1 with the input tokens.
    let mut leaves = Vec::new();
    collect_terminals(&cst, &mut leaves);
    assert_eq!(
        leaves.len(),
        tokens.len(),
        "each input token should appear as one CST terminal leaf"
    );

    for (i, leaf) in leaves.into_iter().enumerate() {
        let expected = &tokens[i];
        let expected_lexeme = input
            .get(expected.span.as_range())
            .unwrap_or_else(|| panic!("token span should be valid utf-8 slice: {}", expected.span));
        assert_eq!(leaf.kind, expected.kind);
        assert_eq!(leaf.input_span, Span::new(i, i + 1));
        assert_eq!(leaf.source_span, Some(expected.span));
        assert_eq!(leaf.lexeme.as_deref(), Some(expected_lexeme));
    }
}

#[derive(Debug, Clone)]
struct Leaf<T> {
    kind: T,
    input_span: Span,
    source_span: Option<Span>,
    lexeme: Option<String>,
}

fn collect_terminals<T: earley_parsing_core::TokenKind>(node: &CstNode<T>, out: &mut Vec<Leaf<T>>) {
    match node {
        CstNode::Terminal {
            kind,
            input_span,
            source_span,
            lexeme,
        } => out.push(Leaf {
            kind: *kind,
            input_span: *input_span,
            source_span: *source_span,
            lexeme: lexeme.clone(),
        }),
        CstNode::Epsilon { .. } => {}
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                collect_terminals(child, out);
            }
        }
    }
}

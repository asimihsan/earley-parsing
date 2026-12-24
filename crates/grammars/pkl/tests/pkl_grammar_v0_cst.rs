// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_core::cst::{CstNode, CstOptions, TokenSpanSource};
use earley_parsing_core::{LexToken, ParseOptions, Parser};
use earley_parsing_pkl::PklTok;
use earley_parsing_pkl::grammar::pkl_grammar_v0;
use earley_parsing_pkl::lex::archive::lex_v2_basic_string_escapes;
use std::path::PathBuf;

#[test]
fn pkl_grammar_v0_accepts_module_header_and_extracts_cst() {
    assert_fixture_parses_and_extracts_cst("module_header");
}

#[test]
fn pkl_grammar_v0_accepts_newline_semicolon_and_extracts_cst() {
    assert_fixture_parses_and_extracts_cst("newline_semicolon");
}

fn assert_fixture_parses_and_extracts_cst(stem: &str) {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let input_path = fixtures_dir.join(format!("{stem}.pkl"));
    let input = std::fs::read_to_string(&input_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));

    let full_tokens = lex_v2_basic_string_escapes(&input)
        .unwrap_or_else(|err| panic!("lex failed for {}: {err}", input_path.display()));
    let tokens: Vec<LexToken<PklTok>> = full_tokens
        .into_iter()
        .map(|t| LexToken::new_without_lexeme(t.base_kind, t.span))
        .collect();

    let grammar =
        pkl_grammar_v0().unwrap_or_else(|err| panic!("failed to build pkl grammar v0: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(false)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by pkl_grammar_v0: {}",
        input_path.display()
    );

    let source = TokenSpanSource::new(&tokens, &input);
    let cst1 = result
        .cst(parser.grammar(), &source, CstOptions::default())
        .unwrap_or_else(|err| panic!("cst extraction failed for {}: {err}", input_path.display()));
    let cst2 = result
        .cst(parser.grammar(), &source, CstOptions::default())
        .unwrap_or_else(|err| panic!("cst extraction failed for {}: {err}", input_path.display()));
    assert_eq!(cst1, cst2, "CST extraction should be deterministic");

    assert_all_terminals_have_lexemes(&cst1);
}

fn assert_all_terminals_have_lexemes(node: &CstNode<PklTok>) {
    match node {
        CstNode::Terminal { lexeme, .. } => {
            assert!(
                lexeme.is_some(),
                "expected terminal nodes to include lexemes"
            );
        }
        CstNode::Epsilon { .. } => {}
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                assert_all_terminals_have_lexemes(child);
            }
        }
    }
}

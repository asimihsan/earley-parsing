// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_core::cst::{CstNode, CstOptions, TokenSpanSource};
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::{LexToken, ParseOptions, Parser};
use earley_parsing_pkl::PklParseTok;
use earley_parsing_pkl::grammar::pkl_grammar_module_current;
use earley_parsing_pkl::lex::archive::lex_v3_multiline_strings;
use earley_parsing_pkl::splitting::apply_kind_splitting;
use std::path::PathBuf;

#[test]
fn pkl_grammar_module_current_accepts_module_import_amends_expr_v5_ok_and_extracts_cst() {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let input_path = fixtures_dir.join("module_import_amends_expr_v5_ok.pkl");
    let input = std::fs::read_to_string(&input_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));

    let mut full_tokens = lex_v3_multiline_strings(&input)
        .unwrap_or_else(|err| panic!("lex failed for {}: {err}", input_path.display()));
    apply_kind_splitting(&mut full_tokens);

    let tokens: Vec<LexToken<PklParseTok>> = full_tokens
        .into_iter()
        .map(|t| LexToken::new_without_lexeme(t.parse_kind, t.span))
        .collect();

    let grammar = pkl_grammar_module_current()
        .unwrap_or_else(|err| panic!("failed to build current pkl module grammar: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();
    let result = parser.parse(&tokens, options);

    assert!(
        result.accepted,
        "fixture should be accepted by current pkl module grammar: {}",
        input_path.display()
    );
    assert_eq!(
        result.parse_count,
        Some(ParseCount::One),
        "expected unambiguous parse count for {}",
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

fn assert_all_terminals_have_lexemes(node: &CstNode<PklParseTok>) {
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

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_pkl::grammar::pkl_grammar_module_current;

mod support;

use support::{lex_fixture_as_parse_tokens, lex_input_as_parse_tokens};

fn parse_with_current_module_grammar(
    tokens: &[earley_parsing_core::LexToken<earley_parsing_pkl::PklParseTok>],
) -> bool {
    let grammar = pkl_grammar_module_current()
        .unwrap_or_else(|err| panic!("failed to build current pkl module grammar: {err}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();
    parser.parse(tokens, options).accepted
}

#[test]
fn pkl_grammar_module_current_accepts_import_alias_fixture() {
    let (tokens, _input, input_path) = lex_fixture_as_parse_tokens("module_import_alias_ok");
    assert!(
        parse_with_current_module_grammar(&tokens),
        "fixture should be accepted by current pkl module grammar: {}",
        input_path.display()
    );
}

#[test]
fn pkl_grammar_module_current_accepts_import_star_alias_fixture() {
    let (tokens, _input, input_path) = lex_fixture_as_parse_tokens("module_import_star_alias_ok");
    assert!(
        parse_with_current_module_grammar(&tokens),
        "fixture should be accepted by current pkl module grammar: {}",
        input_path.display()
    );
}

#[test]
fn pkl_grammar_module_current_rejects_import_alias_missing_identifier() {
    let input = "module example.project\n\nimport* \"foo.pkl\" as\n\nx = 1\n";
    let tokens = lex_input_as_parse_tokens(input)
        .unwrap_or_else(|err| panic!("lex should succeed for rejection fixture: {err}"));

    assert!(
        !parse_with_current_module_grammar(&tokens),
        "invalid import alias form should be rejected"
    );
}

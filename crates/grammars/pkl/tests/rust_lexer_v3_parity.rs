// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_pkl::lex::archive::lex_v3_multiline_strings;
use earley_parsing_pkl::token_dump::write_token_dump_v0;
use std::path::PathBuf;

#[test]
fn rust_lexer_v3_matches_string_multiline_fixture() {
    assert_fixture_matches_golden("string_multiline");
}

#[test]
fn rust_lexer_v3_matches_expr_member_access_unary_minus_fixture() {
    assert_fixture_matches_golden("expr_member_access_unary_minus_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_unary_minus_pow_fixture() {
    assert_fixture_matches_golden("expr_unary_minus_pow_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_pipe_left_assoc_fixture() {
    assert_fixture_matches_golden("expr_pipe_left_assoc_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_is_precedence_and_type_union_nullable_fixture() {
    assert_fixture_matches_golden("expr_is_precedence_and_type_union_nullable_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_as_type_args_fixture() {
    assert_fixture_matches_golden("expr_as_type_args_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_int_div_mod_precedence_fixture() {
    assert_fixture_matches_golden("expr_int_div_mod_precedence_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_keyword_literals_fixture() {
    assert_fixture_matches_golden("expr_keyword_literals_ok");
}

#[test]
fn rust_lexer_v3_matches_expr_string_literals_fixture() {
    assert_fixture_matches_golden("expr_string_literals_ok");
}

fn assert_fixture_matches_golden(stem: &str) {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let input_path = fixtures_dir.join(format!("{stem}.pkl"));
    let expected_path = fixtures_dir.join(format!("{stem}.tokens"));

    let input = std::fs::read_to_string(&input_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));
    let expected = std::fs::read_to_string(&expected_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", expected_path.display()));

    let tokens = lex_v3_multiline_strings(&input)
        .unwrap_or_else(|err| panic!("lex failed for {}: {err}", input_path.display()));
    let actual = write_token_dump_v0(&tokens, &input)
        .unwrap_or_else(|err| panic!("dump failed for {}: {err}", input_path.display()));

    assert_eq!(
        normalize_newlines(&actual),
        normalize_newlines(&expected),
        "mismatch for fixture {}",
        input_path.display()
    );
}

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n")
}

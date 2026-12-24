// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_pkl::lex::archive::lex_v0_non_string;
use earley_parsing_pkl::token_dump::write_token_dump_v0;
use std::path::PathBuf;

#[test]
fn rust_lexer_v0_matches_expr_ops_fixture() {
    assert_fixture_matches_golden("expr_ops");
}

#[test]
fn rust_lexer_v0_matches_newline_semicolon_fixture() {
    assert_fixture_matches_golden("newline_semicolon");
}

#[test]
fn rust_lexer_v0_matches_expr_numeric_literals_fixture() {
    assert_fixture_matches_golden("expr_numeric_literals_ok");
}

#[test]
fn rust_lexer_v0_matches_expr_coalesce_right_assoc_fixture() {
    assert_fixture_matches_golden("expr_coalesce_right_assoc_ok");
}

#[test]
fn rust_lexer_v0_matches_expr_qdot_fixture() {
    assert_fixture_matches_golden("expr_qdot_ok");
}

#[test]
fn rust_lexer_v0_matches_expr_non_null_fixture() {
    assert_fixture_matches_golden("expr_non_null_ok");
}

#[test]
fn rust_lexer_v0_matches_expr_bool_precedence_fixture() {
    assert_fixture_matches_golden("expr_bool_precedence_ok");
}

#[test]
fn rust_lexer_v0_matches_expr_bool_left_assoc_fixture() {
    assert_fixture_matches_golden("expr_bool_left_assoc_ok");
}

fn assert_fixture_matches_golden(stem: &str) {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let input_path = fixtures_dir.join(format!("{stem}.pkl"));
    let expected_path = fixtures_dir.join(format!("{stem}.tokens"));

    let input = std::fs::read_to_string(&input_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));
    let expected = std::fs::read_to_string(&expected_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", expected_path.display()));

    let tokens = lex_v0_non_string(&input)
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

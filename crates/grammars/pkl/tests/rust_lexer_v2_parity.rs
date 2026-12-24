// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_pkl::lex::archive::lex_v2_basic_string_escapes;
use earley_parsing_pkl::token_dump::write_token_dump_v0;
use std::path::PathBuf;

#[test]
fn rust_lexer_v2_matches_string_escapes_fixture() {
    assert_fixture_matches_golden("string_escapes");
}

fn assert_fixture_matches_golden(stem: &str) {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let input_path = fixtures_dir.join(format!("{stem}.pkl"));
    let expected_path = fixtures_dir.join(format!("{stem}.tokens"));

    let input = std::fs::read_to_string(&input_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", input_path.display()));
    let expected = std::fs::read_to_string(&expected_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", expected_path.display()));

    let tokens = lex_v2_basic_string_escapes(&input)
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

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Pkl fixture smoke tests for early scaffolding.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::ParseOptions;
use earley_parsing_pkl::harness::{PklParseError, dump_tokens, parse_module};
use std::fs;
use std::path::PathBuf;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

#[test]
fn fixtures_are_present_and_harness_is_wired() {
    let dir = fixtures_dir();
    let entries = fs::read_dir(&dir)
        .unwrap_or_else(|error| panic!("failed to read fixtures dir {}: {error}", dir.display()));

    let mut pkl_files: usize = 0;
    let mut lex_ok: usize = 0;
    let mut parse_ok: usize = 0;

    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("failed to read fixture entry: {error}"));
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|ext| ext.to_str()) != Some("pkl") {
            continue;
        }

        let input = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("failed to read fixture {}: {error}", path.display()));

        let lex_result = dump_tokens(&input);
        match lex_result {
            Ok(tokens) => {
                assert!(
                    !tokens.is_empty(),
                    "expected tokens for fixture {}",
                    path.display()
                );
                lex_ok += 1;
            }
            Err(err) => {
                assert!(
                    err.byte_index().is_some(),
                    "expected byte index for lex error in {}",
                    path.display()
                );
            }
        }

        let options = ParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();
        match parse_module(&input, options) {
            Ok(_) => {
                parse_ok += 1;
            }
            Err(PklParseError::Lex(err)) => {
                assert!(
                    err.byte_index().is_some(),
                    "expected byte index for parse lex error in {}",
                    path.display()
                );
            }
            Err(PklParseError::Grammar(err)) => {
                panic!(
                    "unexpected grammar build error for {}: {err}",
                    path.display()
                );
            }
        }

        pkl_files += 1;
    }

    assert!(
        pkl_files >= 3,
        "expected at least 3 .pkl fixtures in {}, found {pkl_files}",
        dir.display()
    );
    assert!(
        lex_ok >= 1,
        "expected at least one fixture to lex successfully"
    );
    assert!(
        parse_ok >= 1,
        "expected at least one fixture to parse successfully"
    );
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSON fixture-based acceptance tests.

use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_grammars::json::{grammar_builder, lex};
use std::fs;
use std::path::PathBuf;

#[test]
fn json_fixture_acceptance() {
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("json");
    let entries = fs::read_dir(&fixtures_dir).unwrap_or_else(|error| {
        panic!(
            "failed to read fixtures dir {}: {error}",
            fixtures_dir.display()
        )
    });

    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let mut failures = Vec::new();

    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("failed to read fixture entry: {error}"));
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };

        let expected = if file_name.starts_with("y_") {
            true
        } else if file_name.starts_with("n_") {
            false
        } else {
            continue;
        };

        let input = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("failed to read fixture {}: {error}", path.display()));
        let tokens = lex(&input);
        let result = parser.parse(&tokens, options);

        if result.accepted != expected {
            failures.push(format!(
                "fixture {file_name} expected accepted={expected} but got {}",
                result.accepted
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "fixture failures:\n{}",
        failures.join("\n")
    );
}

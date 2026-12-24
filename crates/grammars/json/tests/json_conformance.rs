// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `JSONTestSuite` conformance tests (ignored by default).

use earley_parsing_core::grammar::Grammar;
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_grammars::json::{JsonTok, grammar_builder, lex};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct SkipCase {
    file: &'static str,
    reason: &'static str,
    issue: &'static str,
}

const SKIPS: &[SkipCase] = &[];

#[test]
fn json_testsuite_conformance_builder() {
    assert!(SKIPS.len() <= 3, "skip list exceeds maximum of 3 entries");

    let root = testsuite_root();
    let parsing_dir = root.join("test_parsing");
    assert!(
        parsing_dir.is_dir(),
        "missing JSONTestSuite data at {}; run `mise install`",
        parsing_dir.display()
    );

    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    run_conformance("builder", grammar, &parsing_dir);
}

fn testsuite_root() -> PathBuf {
    if let Ok(dir) = env::var("JSON_TEST_SUITE_DIR") {
        return PathBuf::from(dir);
    }

    workspace_root()
        .join("target")
        .join("fixtures")
        .join("json-testsuite")
}

fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.ancestors().nth(3).map_or_else(
        || {
            panic!(
                "json crate should be nested under crates/grammars/<name>; manifest_dir={}",
                manifest_dir.display()
            )
        },
        Path::to_path_buf,
    )
}

fn run_conformance(label: &str, grammar: Grammar<JsonTok>, parsing_dir: &Path) {
    let parser = Parser::new(Arc::new(grammar));
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let mut failures = Vec::new();
    let mut serde_divergences = Vec::new();
    let mut skipped = Vec::new();

    for (prefix, expected) in [("y_", true), ("n_", false)] {
        let tests = collect_tests(parsing_dir, prefix);
        for path in tests {
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };

            if let Some(skip) = skip_for(file_name) {
                skipped.push(format!(
                    "{file_name}: {} (issue: {})",
                    skip.reason, skip.issue
                ));
                continue;
            }

            let bytes = fs::read(&path)
                .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
            let serde_ok = serde_json::from_slice::<serde_json::Value>(&bytes).is_ok();

            let input = match String::from_utf8(bytes) {
                Ok(text) => text,
                Err(error) => {
                    if expected {
                        failures.push(format!(
                            "{file_name} expected valid UTF-8 for y_ test: {error}"
                        ));
                    } else if serde_ok {
                        serde_divergences
                            .push(format!("{file_name} invalid UTF-8 but serde_json accepted"));
                    }
                    continue;
                }
            };

            let tokens = lex(&input);
            let result = parser.parse(&tokens, options);

            if expected {
                if !result.accepted {
                    failures.push(format!("{file_name} rejected by {label} grammar"));
                }
                if !serde_ok {
                    failures.push(format!("{file_name} rejected by serde_json"));
                }
            } else {
                if result.accepted {
                    failures.push(format!("{file_name} accepted by {label} grammar"));
                }
                if serde_ok {
                    serde_divergences.push(format!("{file_name} accepted by serde_json"));
                }
            }
        }
    }

    if !skipped.is_empty() {
        eprintln!("skipped JSONTestSuite cases:\n{}", skipped.join("\n"));
    }

    if !serde_divergences.is_empty() {
        eprintln!(
            "serde_json divergences (informational):\n{}",
            serde_divergences.join("\n")
        );
    }

    assert!(
        failures.is_empty(),
        "JSONTestSuite failures:\n{}",
        failures.join("\n")
    );
}

fn collect_tests(root: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    visit_tests(root, prefix, &mut files);
    files.sort_by_key(|path| path.to_string_lossy().to_string());
    files
}

fn visit_tests(root: &Path, prefix: &str, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(root)
        .unwrap_or_else(|error| panic!("failed to read directory {}: {error}", root.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|error| panic!("failed to read entry: {error}"));
        let path = entry.path();
        if path.is_dir() {
            visit_tests(&path, prefix, out);
            continue;
        }
        if let Some(name) = path.file_name().and_then(|file| file.to_str())
            && name.starts_with(prefix)
        {
            out.push(path);
        }
    }
}

fn skip_for(file_name: &str) -> Option<&'static SkipCase> {
    SKIPS.iter().find(|skip| skip.file == file_name)
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSONC acceptance tests.

use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_grammars::json::{grammar_builder, lex as lex_json};
use earley_parsing_grammars::jsonc::lex as lex_jsonc;

#[test]
fn jsonc_accepts_comments_but_strict_json_does_not() {
    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = Parser::new(grammar);
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let input = r#"
    {
      // line comment
      "a": 1,
      /* block comment */
      "b": [true, false, null]
    }
    "#;

    let strict_tokens = lex_json(input);
    let strict = parser.parse(&strict_tokens, options);
    assert!(
        !strict.accepted,
        "strict JSON lexer should reject comment-containing input"
    );

    let jsonc_tokens = lex_jsonc(input);
    let jsonc = parser.parse(&jsonc_tokens, options);
    assert!(
        jsonc.accepted,
        "JSONC lexer should accept comment-containing input"
    );
}

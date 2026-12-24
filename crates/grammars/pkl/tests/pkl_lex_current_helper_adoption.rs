// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use earley_parsing_pkl::{PklTok, lex_current};

fn base_kinds(input: &str) -> Vec<PklTok> {
    let tokens = match lex_current(input) {
        Ok(tokens) => tokens,
        Err(err) => panic!("lex_current should succeed: {err}"),
    };

    tokens.into_iter().map(|tok| tok.base_kind).collect()
}

#[test]
fn lex_current_helper_adoption_keeps_keyword_classification() {
    let kinds = base_kinds("module import amends as foo");

    assert_eq!(
        kinds,
        vec![
            PklTok::Module,
            PklTok::Import,
            PklTok::Amends,
            PklTok::As,
            PklTok::Identifier,
            PklTok::Eof,
        ]
    );
}

#[test]
fn lex_current_helper_adoption_preserves_identifier_boundary_behavior() {
    let kinds = base_kinds("moduleX importY amendsZ asZ");

    assert_eq!(
        kinds,
        vec![
            PklTok::Identifier,
            PklTok::Identifier,
            PklTok::Identifier,
            PklTok::Identifier,
            PklTok::Eof,
        ]
    );
}

#[test]
fn lex_current_helper_adoption_import_star_alias_tokenization_is_explicit() {
    let kinds = base_kinds("import* as foo");

    assert_eq!(
        kinds,
        vec![
            PklTok::Import,
            PklTok::Star,
            PklTok::As,
            PklTok::Identifier,
            PklTok::Eof,
        ]
    );
}

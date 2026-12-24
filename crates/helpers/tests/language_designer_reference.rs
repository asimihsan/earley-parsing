// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! A small, end-to-end reference for language designers.
//!
//! This integration test is intentionally “copy/paste-able”: it shows how to
//! compose the core engine + helper crate primitives to build a tiny language:
//! - unbounded legacy text-mode local lexing (`Parser::parse_text_unbounded`)
//! - reusable scanners (numbers, Unicode identifiers)
//! - reusable grammar fragments (expression precedence + delimited lists)

#![allow(clippy::unwrap_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::LongestThenPriority;
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use earley_parsing_helpers::lex::{numbers, unicode_ident};
use earley_parsing_helpers::local_lexing::{LexConfigBuilder, TableTerminalLexBuilder};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    // Trivia (does not appear in the grammar).
    Ws,

    // Punctuation/operators.
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Plus,
    Star,

    // Atoms.
    Ident,
    Number,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn scan_number(bytes: &[u8], start: usize) -> Option<usize> {
    let cfg = numbers::NumberScanConfig::json_like();
    numbers::scan_number_lenient(bytes, start, cfg).map(|scan| scan.end)
}

#[test]
fn reference_mini_language_parses_exprs_and_lists_in_text_mode() {
    // ---------------------------------------------------------------------
    // 1) Grammar
    // ---------------------------------------------------------------------
    let mut builder = GrammarBuilder::new("Expr").unwrap();
    let expr = builder.start();
    let atom = builder.nt("Atom").unwrap();
    let list = builder.nt("List").unwrap();

    // Expr precedence ladder (tight → loose):
    // - `*` binds tighter than `+`
    builder
        .expr_ladder(expr, atom)
        .infix_left_named("Mul", [Tok::Star])
        .infix_left([Tok::Plus])
        .emit()
        .unwrap();

    let t = |tok| Symbol::T(tok);

    // Atom:
    // - number
    // - ident
    // - parenthesized expression
    // - list literal
    builder
        .rule(atom)
        .rhs([t(Tok::Number)])
        .alt([t(Tok::Ident)])
        .alt([t(Tok::LParen), Symbol::N(expr), t(Tok::RParen)])
        .alt([Symbol::N(list)]);

    // List literal: `[ expr (, expr)* ,? ]`
    builder
        .delimited_sep_by0_trailing(list)
        .open(&Tok::LBracket)
        .item(expr)
        .sep(&Tok::Comma)
        .close(&Tok::RBracket)
        .emit();

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    // ---------------------------------------------------------------------
    // 2) Lexer (table-driven) + config
    // ---------------------------------------------------------------------
    let lexer = TableTerminalLexBuilder::new()
        .whitespace(Tok::Ws)
        .single_bytes([
            (Tok::LParen, b'('),
            (Tok::RParen, b')'),
            (Tok::LBracket, b'['),
            (Tok::RBracket, b']'),
            (Tok::Comma, b','),
            (Tok::Plus, b'+'),
            (Tok::Star, b'*'),
        ])
        .scanner_str_option(Tok::Ident, unicode_ident::scan_ident_unicode)
        .scanner_bytes_option(Tok::Number, scan_number)
        .build();

    let lex = LexConfigBuilder::new()
        .canonicalize_trivia([Tok::Ws])
        .build();

    let options = TextParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    // ---------------------------------------------------------------------
    // 3) Representative acceptance tests
    // ---------------------------------------------------------------------
    for input in [
        "a + 2 * 3",
        "[a, 1 + 2,]",
        "(a + 1) * [b, 2]",
        // Unicode identifiers are supported by the `unicode_ident` scanner.
        "变量 + 1",
    ] {
        let mut lexer = lexer.clone();
        let mut selector = LongestThenPriority;
        let accepted = parser
            .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
            .unwrap()
            .accepted;
        assert!(accepted, "expected accept: {input}");
    }
}

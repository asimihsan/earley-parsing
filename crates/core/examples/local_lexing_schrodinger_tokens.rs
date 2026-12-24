#![allow(missing_docs)]
#![allow(clippy::expect_used)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Runnable demo: “Schrödinger tokens” (same span, multiple kinds).
//!
//! This models the “lexer hack” shape without actually depending on a symbol table:
//! the token at a span can be either `Ident` or `TypeName`, preserved in the SPPF for
//! later semantic filtering.
//!
//! Run:
//!   cargo run -p earley-parsing-core --example `local_lexing_schrodinger_tokens`
//!
//! Output:
//! - Writes a packed SPPF Mermaid DAG under `target/earley-parsing/mermaid/packed-sppf/`.

#[path = "util/mermaid.rs"]
mod mermaid_util;

use earley_parsing_core::forest::PackedSppfVizOpts;
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{AllMaximalByLength, LexConfig, Lexed, TerminalLex};
use earley_parsing_core::{GrammarBuilder, Parser, Span, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Ident,
    TypeName,
    Star,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct Lexer;

impl TerminalLex<Tok> for Lexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::Star => {
                if input[start..].starts_with('*') {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 1,
                    });
                }
            }
            Tok::Ident => {
                // Ident matches ASCII letters (both upper and lower).
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_alphabetic() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed { kind: *kind, end });
                }
            }
            Tok::TypeName => {
                // TypeName matches a single leading uppercase word.
                let mut end = start;
                let mut saw_any = false;
                for (idx, ch) in input[start..].chars().enumerate() {
                    if idx == 0 {
                        if !ch.is_ascii_uppercase() {
                            break;
                        }
                        saw_any = true;
                        end += ch.len_utf8();
                        continue;
                    }
                    if ch.is_ascii_alphabetic() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if saw_any && end > start {
                    out.push(Lexed { kind: *kind, end });
                }
            }
        }
    }
}

fn main() {
    // A tiny “declaration” shape:
    //   Decl -> TypeName '*' Ident
    //   Decl -> Ident    '*' Ident
    let mut builder = GrammarBuilder::new("Decl").unwrap();
    let decl = builder.start();
    builder.rule(decl).rhs([
        Symbol::T(Tok::TypeName),
        Symbol::T(Tok::Star),
        Symbol::T(Tok::Ident),
    ]);
    builder.rule(decl).rhs([
        Symbol::T(Tok::Ident),
        Symbol::T(Tok::Star),
        Symbol::T(Tok::Ident),
    ]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        cohorts: vec![vec![Tok::Ident, Tok::TypeName]],
        ..LexConfig::default()
    };

    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();

    let input = "T*x";
    let mut lexer = Lexer;
    let mut selector = AllMaximalByLength;
    let result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
        .unwrap();

    assert!(result.accepted);
    assert_eq!(
        result.parse_count.expect("parse_count"),
        ParseCount::Many,
        "the first token span should be ambiguous (Ident vs TypeName)"
    );
    println!("accepted, parse_count={:?}", result.parse_count);

    let forest = result.forest.expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), result.parsed_span)
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_schrodinger_tokens",
        "ambiguous_typename_vs_ident",
        input,
        result.parsed_span,
        result.parse_count,
        parser.grammar(),
        &forest,
        root,
        PackedSppfVizOpts::default(),
    )
    .expect("write packed SPPF mermaid");
    println!("wrote packed SPPF DAG: {}", dag_path.display());

    let span = Span::new(0, 1);
    assert!(
        forest.root_span(Symbol::T(Tok::Ident), span).is_some(),
        "expected Ident terminal leaf at {span:?}"
    );
    assert!(
        forest.root_span(Symbol::T(Tok::TypeName), span).is_some(),
        "expected TypeName terminal leaf at {span:?}"
    );
    println!("forest contains both Ident and TypeName leaves at {span:?}");

    println!("ok");
}

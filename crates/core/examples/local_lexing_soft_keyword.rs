#![allow(missing_docs)]
#![allow(clippy::expect_used)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Runnable demo: soft keywords via local lexing.
//!
//! Run:
//!   cargo run -p earley-parsing-core --example `local_lexing_soft_keyword`
//!
//! Output:
//! - Writes packed SPPF Mermaid DAGs under `target/earley-parsing/mermaid/packed-sppf/`.

#[path = "util/mermaid.rs"]
mod mermaid_util;

use earley_parsing_core::forest::PackedSppfVizOpts;
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    AllMaximalByLength, LexConfig, Lexed, LongestThenPriority, TerminalLex,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Ident,
    AwaitKw,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct SoftKeywordLexer;

impl TerminalLex<Tok> for SoftKeywordLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::AwaitKw => {
                if input[start..].starts_with("await") {
                    out.push(Lexed {
                        kind: Tok::AwaitKw,
                        end: start + 5,
                    });
                }
            }
            Tok::Ident => {
                // Ident matches ASCII lowercase words, including the lexeme "await".
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_lowercase() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed {
                        kind: Tok::Ident,
                        end,
                    });
                }
            }
        }
    }
}

fn main() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Ident)])
        .alt([Symbol::T(Tok::AwaitKw)]);
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        // Cohort ensures both terminals are considered together when either is demanded.
        cohorts: vec![vec![Tok::Ident, Tok::AwaitKw]],
        ..LexConfig::default()
    };

    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();

    let input = "await";

    let mut lexer = SoftKeywordLexer;
    let mut keep_ambiguity = AllMaximalByLength;
    let ambiguous = parser
        .parse_text_unbounded(input, &mut lexer, &mut keep_ambiguity, &lex, options)
        .unwrap();
    assert!(ambiguous.accepted);
    assert_eq!(
        ambiguous.parse_count.expect("parse_count"),
        ParseCount::Many,
        "soft keyword should admit both Ident and AwaitKw at the same span"
    );
    println!(
        "AllMaximalByLength: accepted, parse_count={:?}",
        ambiguous.parse_count
    );

    let forest = ambiguous.forest.as_ref().expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), ambiguous.parsed_span)
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_soft_keyword",
        "all_maximal_by_length",
        input,
        ambiguous.parsed_span,
        ambiguous.parse_count,
        parser.grammar(),
        forest,
        root,
        PackedSppfVizOpts::default(),
    )
    .expect("write packed SPPF mermaid");
    println!("wrote packed SPPF DAG: {}", dag_path.display());

    let mut lexer = SoftKeywordLexer;
    let mut deterministic = LongestThenPriority;
    let deterministic_result = parser
        .parse_text_unbounded(input, &mut lexer, &mut deterministic, &lex, options)
        .unwrap();
    assert!(deterministic_result.accepted);
    assert_eq!(
        deterministic_result.parse_count.expect("parse_count"),
        ParseCount::One,
        "default selector should choose a single interpretation deterministically"
    );
    println!(
        "LongestThenPriority: accepted, parse_count={:?}",
        deterministic_result.parse_count
    );

    let forest = deterministic_result.forest.as_ref().expect("forest");
    let root = forest
        .root_span(
            Symbol::N(parser.grammar().start),
            deterministic_result.parsed_span,
        )
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_soft_keyword",
        "longest_then_priority",
        input,
        deterministic_result.parsed_span,
        deterministic_result.parse_count,
        parser.grammar(),
        forest,
        root,
        PackedSppfVizOpts::default(),
    )
    .expect("write packed SPPF mermaid");
    println!("wrote packed SPPF DAG: {}", dag_path.display());

    println!("ok");
}

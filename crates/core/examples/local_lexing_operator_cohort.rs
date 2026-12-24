#![allow(missing_docs)]
#![allow(clippy::expect_used)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Runnable demo: operator cohorts (`=`, `==`, `===`) and selector semantics.
//!
//! Run:
//!   cargo run -p earley-parsing-core --example `local_lexing_operator_cohort`
//!
//! Output:
//! - Writes packed SPPF Mermaid DAGs under `target/earley-parsing/mermaid/packed-sppf/`.

#[path = "util/mermaid.rs"]
mod mermaid_util;

use earley_parsing_core::forest::PackedSppfVizOpts;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    KeepAll, LexConfig, Lexed, LongestThenPriority, TerminalLex,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Eq,
    EqEq,
    EqEqEq,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct OperatorLexer;

impl TerminalLex<Tok> for OperatorLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::EqEqEq => {
                if input[start..].starts_with("===") {
                    out.push(Lexed {
                        kind: Tok::EqEqEq,
                        end: start + 3,
                    });
                }
            }
            Tok::EqEq => {
                if input[start..].starts_with("==") {
                    out.push(Lexed {
                        kind: Tok::EqEq,
                        end: start + 2,
                    });
                }
            }
            Tok::Eq => {
                if input[start..].starts_with('=') {
                    out.push(Lexed {
                        kind: Tok::Eq,
                        end: start + 1,
                    });
                }
            }
        }
    }
}

fn main() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();

    // This grammar accepts either:
    // - one `===` token, or
    // - three `=` tokens.
    builder.rule(s).rhs([Symbol::T(Tok::EqEqEq)]).alt([
        Symbol::T(Tok::Eq),
        Symbol::T(Tok::Eq),
        Symbol::T(Tok::Eq),
    ]);

    // Ensure `EqEq` exists in the grammar so it can participate in cohorts.
    let unreachable = builder.nt("Unreachable").unwrap();
    builder.rule(unreachable).rhs([Symbol::T(Tok::EqEq)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        cohorts: vec![vec![Tok::Eq, Tok::EqEq, Tok::EqEqEq]],
        ..LexConfig::default()
    };

    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();

    let input = "===";

    // Classic-default behavior: maximal munch within a cohort.
    let mut lexer = OperatorLexer;
    let mut default_selector = LongestThenPriority;
    let strict = parser
        .parse_text_unbounded(input, &mut lexer, &mut default_selector, &lex, options)
        .unwrap();
    assert!(strict.accepted);
    println!(
        "LongestThenPriority: accepted, parse_count={:?} (classic maximal-munch within cohort)",
        strict.parse_count
    );

    let forest = strict.forest.as_ref().expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), strict.parsed_span)
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_operator_cohort",
        "longest_then_priority",
        input,
        strict.parsed_span,
        strict.parse_count,
        parser.grammar(),
        forest,
        root,
        PackedSppfVizOpts::default(),
    )
    .expect("write packed SPPF mermaid");
    println!("wrote packed SPPF DAG: {}", dag_path.display());

    // Intentional ambiguity: keep all candidates and let the grammar decide.
    let mut lexer = OperatorLexer;
    let mut keep_all = KeepAll;
    let ambiguous = parser
        .parse_text_unbounded(input, &mut lexer, &mut keep_all, &lex, options)
        .unwrap();
    assert!(
        ambiguous.accepted,
        "KeepAll should admit both `===` and `=` tokens, allowing multiple parses"
    );
    println!(
        "KeepAll: accepted, parse_count={:?} (ambiguity preserved; grammar can choose)",
        ambiguous.parse_count
    );

    let forest = ambiguous.forest.as_ref().expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), ambiguous.parsed_span)
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_operator_cohort",
        "keep_all",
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

    println!("ok");
}

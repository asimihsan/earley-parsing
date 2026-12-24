#![allow(missing_docs)]
#![allow(clippy::expect_used)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Runnable demo: two-pass recovery with ε tokens.
//!
//! Run:
//!   cargo run -p earley-parsing-core --example `local_lexing_recovery_two_pass`
//!
//! Output:
//! - Writes a packed SPPF Mermaid DAG under `target/earley-parsing/mermaid/packed-sppf/`.

#[path = "util/mermaid.rs"]
mod mermaid_util;

use earley_parsing_core::forest::PackedSppfVizOpts;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
use earley_parsing_core::{GrammarBuilder, Parser, Span, TextParseMode, TextParseOptions};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Ident,
    Semi,
    MissingSemi,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct RecoveryLexer;

impl TerminalLex<Tok> for RecoveryLexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        match kind {
            Tok::Ident => {
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_lowercase() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed { kind: *kind, end });
                }
            }
            Tok::Semi => {
                if input[start..].starts_with(';') {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 1,
                    });
                }
            }
            Tok::MissingSemi => {
                // Recovery-only ε token: "pretend a semicolon was here".
                out.push(Lexed {
                    kind: *kind,
                    end: start,
                });
            }
        }
    }
}

fn main() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::Ident), Symbol::T(Tok::Semi)])
        .alt([Symbol::T(Tok::Ident), Symbol::T(Tok::MissingSemi)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        error_terminals: vec![Tok::MissingSemi],
        ..LexConfig::default()
    };

    let input = "value";

    let mut lexer = RecoveryLexer;
    let mut selector = LongestThenPriority;

    let strict_options = TextParseOptions::builder()
        .mode(TextParseMode::Strict)
        .return_forest(true)
        .build();

    let strict = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, strict_options)
        .unwrap();
    assert!(
        !strict.accepted,
        "Strict mode must reject (ε/error-tier disabled)"
    );
    println!("Strict: rejected (as expected)");

    let mut lexer = RecoveryLexer;
    let mut selector = LongestThenPriority;
    let recovery_options = TextParseOptions::builder()
        .mode(TextParseMode::RecoveryEnabled)
        .return_forest(true)
        .build();
    let recovery = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, recovery_options)
        .unwrap();
    assert!(recovery.accepted, "recovery pass should accept");
    println!("RecoveryEnabled: accepted");

    let forest = recovery.forest.expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), recovery.parsed_span)
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_recovery_two_pass",
        "recovery_enabled",
        input,
        recovery.parsed_span,
        recovery.parse_count,
        parser.grammar(),
        &forest,
        root,
        PackedSppfVizOpts::default(),
    )
    .expect("write packed SPPF mermaid");
    println!("wrote packed SPPF DAG: {}", dag_path.display());

    let pos = input.len();
    assert!(
        forest
            .root_span(Symbol::T(Tok::MissingSemi), Span::new(pos, pos))
            .is_some(),
        "expected explicit MissingSemi ε terminal leaf at [{pos},{pos})"
    );
    println!("RecoveryEnabled: forest contains MissingSemi ε leaf at [{pos},{pos})");

    println!("ok");
}

#![allow(missing_docs)]
#![allow(clippy::expect_used)]
#![allow(clippy::unwrap_used)]
// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Runnable demo: comment opener cohorts + trivia canonicalization.
//!
//! Run:
//!   cargo run -p earley-parsing-core --example `local_lexing_trivia_comment_cohort`
//!
//! Output:
//! - Writes a packed SPPF Mermaid DAG under `target/earley-parsing/mermaid/packed-sppf/`.

#[path = "util/mermaid.rs"]
mod mermaid_util;

use earley_parsing_core::forest::PackedSppfVizOpts;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    LexConfig, Lexed, LongestThenPriority, TerminalLex, TriviaConfig, TriviaMode,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Ident,
    Ws,

    Slash,
    LineComment,
    BlockCommentStart,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct Lexer {
    calls: HashMap<Tok, usize>,
}

impl Lexer {
    fn calls(&self, kind: Tok) -> usize {
        *self.calls.get(&kind).unwrap_or(&0)
    }
}

impl TerminalLex<Tok> for Lexer {
    fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
        *self.calls.entry(*kind).or_insert(0) += 1;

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
            Tok::Ws => {
                let mut end = start;
                for ch in input[start..].chars() {
                    if ch.is_ascii_whitespace() {
                        end += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > start {
                    out.push(Lexed { kind: *kind, end });
                }
            }
            Tok::Slash => {
                if input[start..].starts_with('/') {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 1,
                    });
                }
            }
            Tok::LineComment => {
                if input[start..].starts_with("//") {
                    let mut end = start + 2;
                    for b in input.as_bytes()[end..].iter().copied() {
                        if b == b'\n' {
                            break;
                        }
                        end += 1;
                    }
                    out.push(Lexed { kind: *kind, end });
                }
            }
            Tok::BlockCommentStart => {
                if input[start..].starts_with("/*") {
                    out.push(Lexed {
                        kind: *kind,
                        end: start + 2,
                    });
                }
            }
        }
    }
}

fn main() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::Ident)]);

    // Ensure `Slash` is present in the grammar so it participates in cohorts.
    // (The comment terminals are trivia-only and should not need to appear in the grammar.)
    let unreachable = builder.nt("Unreachable").unwrap();
    builder.rule(unreachable).rhs([Symbol::T(Tok::Slash)]);

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let lex = LexConfig {
        cohorts: vec![vec![Tok::Slash, Tok::LineComment, Tok::BlockCommentStart]],
        trivia: TriviaConfig {
            mode: TriviaMode::Canonicalize,
            terminals: vec![Tok::Ws, Tok::LineComment, Tok::BlockCommentStart],
        },
        ..LexConfig::default()
    };

    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(false)
        .build();

    let input = "//comment\nvalue";

    let mut lexer = Lexer::default();
    let mut selector = LongestThenPriority;
    let result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
        .unwrap();
    assert!(result.accepted);

    let forest = result.forest.as_ref().expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), result.parsed_span)
        .expect("root");
    let dag_path = mermaid_util::write_packed_sppf_mermaid(
        "local_lexing_trivia_comment_cohort",
        "canonicalize_comment",
        input,
        result.parsed_span,
        result.parse_count,
        parser.grammar(),
        forest,
        root,
        PackedSppfVizOpts::default(),
    )
    .expect("write packed SPPF mermaid");
    println!("wrote packed SPPF DAG: {}", dag_path.display());

    assert!(
        lexer.calls(Tok::Slash) > 0,
        "cohort expansion during canonicalization should cause Slash to be considered"
    );

    println!("accepted, canon skipped comment trivia");
    println!(
        "lex_at calls: Slash={} LineComment={} BlockCommentStart={} Ws={} Ident={}",
        lexer.calls(Tok::Slash),
        lexer.calls(Tok::LineComment),
        lexer.calls(Tok::BlockCommentStart),
        lexer.calls(Tok::Ws),
        lexer.calls(Tok::Ident)
    );

    println!("ok");
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Snapshot tests that make local-lexing ambiguity visible.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use earley_parsing_core::cst::CstOptions;
use earley_parsing_core::forest::{ParseCount, Traversal};
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::local_lexing::{
    AllMaximalByLength, KeepAll, LexConfig, Lexed, TerminalLex,
};
use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
use std::fmt;
mod support;
use support::init_tracing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
enum SoftTok {
    Ident,
    AwaitKw,
}

impl fmt::Display for SoftTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct SoftKeywordLexer;

impl TerminalLex<SoftTok> for SoftKeywordLexer {
    fn lex_at(&mut self, kind: &SoftTok, input: &str, start: usize, out: &mut Vec<Lexed<SoftTok>>) {
        match kind {
            SoftTok::AwaitKw => {
                if input[start..].starts_with("await") {
                    out.push(Lexed {
                        kind: SoftTok::AwaitKw,
                        end: start + 5,
                    });
                }
            }
            SoftTok::Ident => {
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
                        kind: SoftTok::Ident,
                        end,
                    });
                }
            }
        }
    }
}

#[test]
fn local_lexing_soft_keyword_await_ambiguity_snapshots() {
    init_tracing();

    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(SoftTok::Ident)])
        .alt([Symbol::T(SoftTok::AwaitKw)]);
    let parser = Parser::new(builder.build().unwrap());

    let lex = LexConfig {
        cohorts: vec![vec![SoftTok::Ident, SoftTok::AwaitKw]],
        ..LexConfig::default()
    };
    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();

    let input = "await";
    let mut lexer = SoftKeywordLexer;
    let mut selector = AllMaximalByLength;
    let result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
        .unwrap();

    assert!(result.accepted, "expected input to parse: {input:?}");
    assert_eq!(
        result.parse_count.expect("parse_count"),
        ParseCount::Many,
        "soft keyword should produce multiple parses"
    );

    let forest = result.forest.as_ref().expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), result.parsed_span)
        .expect("root");

    let trees: Vec<_> = Traversal::new(forest, root).take(2).collect();
    assert_eq!(trees.len(), 2, "expected at least two parse trees");

    insta::assert_snapshot!(
        "local_lexing_soft_keyword_await_tree_1",
        trees[0].to_mermaid(parser.grammar())
    );
    insta::assert_snapshot!(
        "local_lexing_soft_keyword_await_tree_2",
        trees[1].to_mermaid(parser.grammar())
    );

    let csts = result
        .csts(parser.grammar(), input, CstOptions::default())
        .expect("cst traversal")
        .take(2)
        .collect::<Result<Vec<_>, _>>()
        .expect("cst extraction");
    assert_eq!(csts.len(), 2, "expected at least two CSTs");

    insta::assert_ron_snapshot!("local_lexing_soft_keyword_await_cst_1", csts[0]);
    insta::assert_ron_snapshot!("local_lexing_soft_keyword_await_cst_2", csts[1]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
enum OpTok {
    Eq,
    EqEq,
    EqEqEq,
}

impl fmt::Display for OpTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Default)]
struct OperatorLexer;

impl TerminalLex<OpTok> for OperatorLexer {
    fn lex_at(&mut self, kind: &OpTok, input: &str, start: usize, out: &mut Vec<Lexed<OpTok>>) {
        match kind {
            OpTok::EqEqEq => {
                if input[start..].starts_with("===") {
                    out.push(Lexed {
                        kind: OpTok::EqEqEq,
                        end: start + 3,
                    });
                }
            }
            OpTok::EqEq => {
                if input[start..].starts_with("==") {
                    out.push(Lexed {
                        kind: OpTok::EqEq,
                        end: start + 2,
                    });
                }
            }
            OpTok::Eq => {
                if input[start..].starts_with('=') {
                    out.push(Lexed {
                        kind: OpTok::Eq,
                        end: start + 1,
                    });
                }
            }
        }
    }
}

#[test]
fn local_lexing_operator_triple_equals_ambiguity_snapshots() {
    init_tracing();

    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(OpTok::EqEqEq)]).alt([
        Symbol::T(OpTok::Eq),
        Symbol::T(OpTok::Eq),
        Symbol::T(OpTok::Eq),
    ]);

    // Ensure `EqEq` is present so it can participate in the cohort.
    let u = builder.nt("Unreachable").unwrap();
    builder.rule(u).rhs([Symbol::T(OpTok::EqEq)]);

    let parser = Parser::new(builder.build().unwrap());

    let lex = LexConfig {
        cohorts: vec![vec![OpTok::Eq, OpTok::EqEq, OpTok::EqEqEq]],
        ..LexConfig::default()
    };
    let options = TextParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(true)
        .build();

    let input = "===";
    let mut lexer = OperatorLexer;
    let mut selector = KeepAll;
    let result = parser
        .parse_text_unbounded(input, &mut lexer, &mut selector, &lex, options)
        .unwrap();

    assert!(result.accepted, "expected input to parse: {input:?}");
    assert_eq!(
        result.parse_count.expect("parse_count"),
        ParseCount::Many,
        "cohort should allow both EqEqEq and Eq Eq Eq parses"
    );

    let forest = result.forest.as_ref().expect("forest");
    let root = forest
        .root_span(Symbol::N(parser.grammar().start), result.parsed_span)
        .expect("root");

    let trees: Vec<_> = Traversal::new(forest, root).take(2).collect();
    assert_eq!(trees.len(), 2, "expected at least two parse trees");

    insta::assert_snapshot!(
        "local_lexing_operator_triple_equals_tree_1",
        trees[0].to_mermaid(parser.grammar())
    );
    insta::assert_snapshot!(
        "local_lexing_operator_triple_equals_tree_2",
        trees[1].to_mermaid(parser.grammar())
    );

    let csts = result
        .csts(parser.grammar(), input, CstOptions::default())
        .expect("cst traversal")
        .take(2)
        .collect::<Result<Vec<_>, _>>()
        .expect("cst extraction");
    assert_eq!(csts.len(), 2, "expected at least two CSTs");

    insta::assert_ron_snapshot!("local_lexing_operator_triple_equals_cst_1", csts[0]);
    insta::assert_ron_snapshot!("local_lexing_operator_triple_equals_cst_2", csts[1]);
}

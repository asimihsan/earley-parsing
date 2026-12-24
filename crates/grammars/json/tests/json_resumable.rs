// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs, clippy::expect_used, clippy::panic)]

#[path = "support/resumable_grammar.rs"]
mod resumable_grammar;

use earley_parsing_core::parser::resumable::{
    BoundedTokenLatticeBuilder, ForestEvent, ForestTraversalSession, LeoMode, ParseCapProfile,
    PrepareSession, RecognitionStrategy, ResumeOutcome, SourceIdentity, TerminalOutcome,
    TextParseSession, TokenEdge,
};
use earley_parsing_core::{ParseOptions, Parser};
use earley_parsing_grammars::json::{JsonTok, grammar_builder, lex};
use resumable_grammar::{prepared_json, terminal_id};
use std::num::NonZeroU32;
use std::sync::Arc;

const fn fuel() -> NonZeroU32 {
    NonZeroU32::new(7).expect("test fuel is non-zero")
}

#[test]
fn real_json_grammar_runs_through_all_bounded_sessions() {
    let caps = ParseCapProfile::default();
    let mut preparation = PrepareSession::new(prepared_json(), caps.clone());
    while matches!(preparation.resume(fuel()), ResumeOutcome::Yielded { .. }) {}
    let TerminalOutcome::Completed(language) =
        preparation.into_terminal().expect("terminal preparation")
    else {
        panic!("JSON preparation must complete")
    };

    let source = SourceIdentity::from_digest(2, [7; 32]);
    let mut lattice = BoundedTokenLatticeBuilder::new(&language, source, caps.clone())
        .expect("bounded JSON lattice");
    lattice
        .push(TokenEdge::new(terminal_id(JsonTok::LBrace), 0, 1))
        .expect("left brace");
    lattice
        .push(TokenEdge::new(terminal_id(JsonTok::RBrace), 1, 2))
        .expect("right brace");

    let mut recognition = TextParseSession::builder()
        .language(Arc::new(language))
        .lattice(lattice.finish())
        .caps(caps.clone())
        .strategy(RecognitionStrategy::Strict)
        .build()
        .expect("JSON recognition session");
    while matches!(recognition.resume(fuel()), ResumeOutcome::Yielded { .. }) {}
    let TerminalOutcome::Completed(recognition) =
        recognition.into_terminal().expect("terminal recognition")
    else {
        panic!("JSON recognition must complete")
    };
    assert!(recognition.accepted());

    let mut traversal = ForestTraversalSession::new(recognition, caps).expect("JSON traversal");
    while matches!(traversal.resume(fuel()), ResumeOutcome::Yielded { .. }) {}
    let TerminalOutcome::Completed(result) = traversal.into_terminal().expect("terminal traversal")
    else {
        panic!("JSON traversal must complete")
    };
    assert!(result.accepted());
    assert_eq!(result.candidates().len(), 1);
    assert_ne!(result.candidates()[0].events(), []);
}

#[test]
fn leo_modes_match_real_json_tokens_spans_and_syntax() {
    let caps = ParseCapProfile::default();
    let mut preparation = PrepareSession::new(prepared_json(), caps.clone());
    while matches!(preparation.resume(fuel()), ResumeOutcome::Yielded { .. }) {}
    let TerminalOutcome::Completed(language) =
        preparation.into_terminal().expect("terminal preparation")
    else {
        panic!("JSON preparation must complete");
    };
    let language = Arc::new(language);
    let sync = Parser::new(grammar_builder().expect("JSON grammar"));
    let array = |len| format!("[{}]", vec!["0"; len].join(", "));
    let small = array(32);
    let large = array(128);
    let mut scaling = Vec::new();
    for (source, measure) in [
        (r#"  {"é": [0, {"x": true}, []]}"#, false),
        ("[0,]", false),
        (small.as_str(), true),
        (large.as_str(), true),
    ] {
        let tokens = lex(source);
        let valid = serde_json::from_str::<serde_json::Value>(source).is_ok();
        assert_eq!(sync.parse(&tokens, ParseOptions::default()).accepted, valid);
        let mut lattice = BoundedTokenLatticeBuilder::new(
            &language,
            SourceIdentity::from_digest(source.len(), [7; 32]),
            caps.clone(),
        )
        .expect("bounded JSON lattice");
        let mut edges = Vec::new();
        for (index, token) in tokens.iter().enumerate() {
            assert!(source.is_char_boundary(token.span.start()));
            assert!(source.is_char_boundary(token.span.end()));
            let start = if index == 0 { 0 } else { token.span.start() };
            let end = tokens
                .get(index + 1)
                .map_or(source.len(), |next| next.span.start());
            assert!(start <= token.span.start() && token.span.end() <= end);
            let terminal = terminal_id(token.kind);
            lattice
                .push(TokenEdge::new(terminal, start, end))
                .expect("JSON lexer edge");
            edges.push((terminal, start, end));
        }

        let lattice = lattice.finish();
        let mut baseline = None;
        for mode in [None, Some(LeoMode::Enabled), Some(LeoMode::Disabled)] {
            let mut session = TextParseSession::builder()
                .language(Arc::clone(&language))
                .lattice(lattice.clone())
                .caps(caps.clone())
                .maybe_leo(mode)
                .build()
                .expect("JSON recognition session");
            while matches!(session.resume(fuel()), ResumeOutcome::Yielded { .. }) {}
            let TerminalOutcome::Completed(recognition) =
                session.into_terminal().expect("terminal recognition")
            else {
                panic!("JSON recognition must complete");
            };
            assert_eq!(recognition.accepted(), valid);
            if measure && mode.is_none() {
                scaling.push((recognition.transitions(), recognition.forest_nodes()));
            }
            let mut traversal =
                ForestTraversalSession::new(recognition, caps.clone()).expect("JSON traversal");
            while matches!(traversal.resume(fuel()), ResumeOutcome::Yielded { .. }) {}
            let TerminalOutcome::Completed(result) =
                traversal.into_terminal().expect("terminal traversal")
            else {
                panic!("JSON traversal must complete");
            };
            assert_eq!(result.derivations(), usize::from(valid));
            let events = result.events();
            if valid {
                let terminals = events
                    .iter()
                    .filter_map(|event| match event {
                        ForestEvent::Terminal {
                            terminal,
                            start,
                            end,
                            ..
                        } => Some((*terminal, *start, *end)),
                        ForestEvent::Production { .. } => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(terminals, edges);
            }
            let expected = baseline.get_or_insert_with(|| events.to_vec());
            assert_eq!(events, expected.as_slice());
        }
    }
    let [(small_work, small_nodes), (large_work, large_nodes)] = scaling.as_slice() else {
        panic!("expected the two measured JSON arrays");
    };
    assert!(large_work <= &(5 * small_work));
    assert!(large_nodes <= &(5 * small_nodes));
}

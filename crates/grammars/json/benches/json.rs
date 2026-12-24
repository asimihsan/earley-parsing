#![allow(missing_docs)]
#![allow(clippy::missing_docs_in_private_items)]
// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0
//! Criterion benchmarks for JSON parsing.

#[path = "../tests/support/resumable_grammar.rs"]
mod resumable_grammar;

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use earley_parsing_core::forest::Traversal;
use earley_parsing_core::parser::resumable::{
    BoundedCst, BoundedTokenLattice, BoundedTokenLatticeBuilder, ForestEvent,
    ForestTraversalSession, ParseCapProfile, PrepareSession, PreparedTextLanguage, Recognition,
    ResumeOutcome, SourceIdentity, TerminalId, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::{LexToken, ParseOptions, ParseStats, Parser, Symbol};
use earley_parsing_grammars::json::{JsonTok, grammar_builder, lex};
use resumable_grammar::{prepared_json, terminal_id};
use sha2::{Digest, Sha256};
use std::{hint::black_box, num::NonZeroU32, sync::Arc};

fn bench_json(c: &mut Criterion) {
    let grammar =
        grammar_builder().unwrap_or_else(|error| panic!("failed to build JSON grammar: {error}"));
    let parser = Parser::new(grammar);

    let tiny_object = r#"{"a":1}"#;
    let tiny_array = r"[true,false,null]";
    let nested_depth = r#"{"a":{"b":{"c":{"d":{"e":{"f":{"g":{"h":{"i":{"j":0}}}}}}}}}}"#;
    let real_world = include_str!("fixtures/real_world.json");

    let cases = [
        ("json_tiny_object", tiny_object),
        ("json_tiny_array", tiny_array),
        ("json_nested_depth_10", nested_depth),
        ("json_real_world", real_world),
    ];

    for (name, input) in cases {
        let tokens = lex(input);
        let stats = parse_and_traverse(&parser, &tokens, true);
        if let Some(stats) = stats {
            println!("{name} stats: {}", format_stats(stats));
        }

        c.bench_function(name, |b| {
            b.iter(|| {
                let _ = parse_and_traverse(&parser, &tokens, false);
            });
        });
    }
}

fn parse_and_traverse(
    parser: &Parser<JsonTok>,
    tokens: &[LexToken<JsonTok>],
    collect_stats: bool,
) -> Option<ParseStats> {
    let options = ParseOptions::builder()
        .return_forest(true)
        .compute_parse_count(false)
        .collect_stats(collect_stats)
        .build();

    let result = parser.parse(tokens, options);
    assert!(result.accepted, "benchmark input rejected by parser");

    let stats = result.stats;
    let Some(forest) = result.forest else {
        panic!("expected parse forest in benchmark");
    };

    let Some(root) = forest.root(Symbol::N(parser.grammar().start), tokens.len()) else {
        panic!("missing SPPF root in benchmark");
    };

    let mut traversal = Traversal::new(&forest, root);
    assert!(
        traversal.next().is_some(),
        "expected at least one parse tree in benchmark traversal"
    );

    stats
}

fn format_stats(stats: ParseStats) -> String {
    format!(
        "columns={} max_col={} total_items={} predicted={} scanned={} completed={} sppf_nodes={} sppf_edges={}",
        stats.chart_columns,
        stats.max_column_len,
        stats.total_items,
        stats.predicted_items,
        stats.scanned_items,
        stats.completed_items,
        stats.sppf_nodes,
        stats.sppf_edges
    )
}

const RESUME_FUEL: NonZeroU32 = NonZeroU32::MIN.saturating_add(1023);

fn prepare_bounded_json(caps: &ParseCapProfile) -> Arc<PreparedTextLanguage<JsonTok>> {
    let mut prepare = PrepareSession::new(prepared_json(), caps.clone());
    while matches!(prepare.resume(RESUME_FUEL), ResumeOutcome::Yielded { .. }) {}
    let Ok(TerminalOutcome::Completed(language)) = prepare.into_terminal() else {
        panic!("bounded JSON grammar preparation failed");
    };
    Arc::new(language)
}

fn json_terminal_spans(
    source_len: usize,
    tokens: &[LexToken<JsonTok>],
) -> impl Iterator<Item = (TerminalId, usize, usize)> + '_ {
    tokens.iter().enumerate().map(move |(index, token)| {
        let start = if index == 0 { 0 } else { token.span.start() };
        let end = tokens
            .get(index + 1)
            .map_or(source_len, |next| next.span.start());
        (terminal_id(token.kind), start, end)
    })
}

fn build_bounded_json_lattice(
    language: &PreparedTextLanguage<JsonTok>,
    caps: &ParseCapProfile,
    identity: SourceIdentity,
    source: &str,
) -> BoundedTokenLattice<JsonTok> {
    let Ok(mut builder) = BoundedTokenLatticeBuilder::new(language, identity, caps.clone()) else {
        panic!("bounded JSON source exceeds its cap");
    };
    let tokens = lex(source);
    for (terminal, start, end) in json_terminal_spans(source.len(), &tokens) {
        assert!(builder.push(TokenEdge::new(terminal, start, end)).is_ok());
    }
    builder.finish()
}

fn recognize_bounded_json(
    language: &Arc<PreparedTextLanguage<JsonTok>>,
    caps: &ParseCapProfile,
    lattice: BoundedTokenLattice<JsonTok>,
) -> Recognition<JsonTok> {
    let Ok(mut session) = TextParseSession::builder()
        .language(Arc::clone(language))
        .lattice(lattice)
        .caps(caps.clone())
        .build()
    else {
        panic!("could not start bounded JSON recognition");
    };
    while matches!(session.resume(RESUME_FUEL), ResumeOutcome::Yielded { .. }) {}
    let Ok(TerminalOutcome::Completed(recognized)) = session.into_terminal() else {
        panic!("bounded JSON recognition failed");
    };
    recognized
}

fn traverse_bounded_json(
    recognized: Recognition<JsonTok>,
    caps: &ParseCapProfile,
) -> BoundedCst<JsonTok> {
    let Ok(mut traversal) = ForestTraversalSession::new(recognized, caps.clone()) else {
        panic!("could not start bounded JSON traversal");
    };
    while matches!(traversal.resume(RESUME_FUEL), ResumeOutcome::Yielded { .. }) {}
    let Ok(TerminalOutcome::Completed(result)) = traversal.into_terminal() else {
        panic!("bounded JSON traversal failed");
    };
    result
}

fn bench_bounded_json(criterion: &mut Criterion) {
    let caps = ParseCapProfile::builder()
        .source_bytes(20_000)
        .positions(20_001)
        .chart_items(300_000)
        .sppf_nodes(300_000)
        .packed_edges(600_000)
        .total_transitions(4_000_000)
        .derivation_output(100_000)
        .build();
    let language = prepare_bounded_json(&caps);
    let fixture = include_str!("fixtures/real_world.json");
    let wide = format!("[{}]", [fixture; 24].join(","));
    let mut group = criterion.benchmark_group("bounded-json");

    for (name, source) in [("reference", fixture), ("wide", wide.as_str())] {
        let identity = SourceIdentity::from_digest(source.len(), Sha256::digest(source).into());
        let lattice = || build_bounded_json_lattice(&language, &caps, identity, source);
        let recognize = || recognize_bounded_json(&language, &caps, lattice());
        let traverse = |forest| traverse_bounded_json(forest, &caps);
        let parsed = traverse(recognize());
        assert!(serde_json::from_str::<serde_json::Value>(source).is_ok());
        assert!(parsed.accepted() && !parsed.overflowed());
        assert_eq!(parsed.derivations(), 1);
        let terminals = parsed.events().iter().filter_map(|event| match event {
            ForestEvent::Terminal {
                terminal,
                start,
                end,
                ..
            } => Some((*terminal, *start, *end)),
            ForestEvent::Production { .. } => None,
        });
        assert!(terminals.eq(json_terminal_spans(source.len(), &lex(source))));

        group.throughput(Throughput::Bytes(source.len() as u64));
        group.bench_function(BenchmarkId::new("lex-lattice", name), |bencher| {
            bencher.iter_batched(|| (), |()| black_box(lattice()), BatchSize::PerIteration);
        });
        group.bench_function(BenchmarkId::new("recognize", name), |bencher| {
            bencher.iter_batched(
                lattice,
                |lattice| black_box(recognize_bounded_json(&language, &caps, lattice)),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("traverse", name), |bencher| {
            bencher.iter_batched(
                recognize,
                |forest| black_box(traverse(forest)),
                BatchSize::PerIteration,
            );
        });
        // Grammar preparation and source hashing are one-time setup. Total includes dropping the CST.
        group.bench_function(BenchmarkId::new("total", name), |bencher| {
            bencher.iter(|| black_box(traverse(recognize())));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_json, bench_bounded_json);
criterion_main!(benches);

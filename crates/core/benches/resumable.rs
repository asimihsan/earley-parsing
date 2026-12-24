// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Criterion timings for bounded parsing, including individual parser phases.

#[path = "support/resumable_outcomes.rs"]
mod resumable_outcomes;
#[path = "../examples/util/resumable_workload.rs"]
mod resumable_workload;

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use earley_parsing_core::parser::resumable::{
    ForestEvent, LeoMode, NonterminalId, ParseCapProfile, PreparedGrammar, PreparedTerminal,
    RawProduction, RawSymbol, SourceIdentity, TerminalId, TerminalKey,
};
use earley_parsing_core::test_util::Tok;
use resumable_workload::{SIZES, Workload, grammar, prepare};
use sha2::{Digest, Sha256};
use std::hint::black_box;

fn bench_resumable(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("resumable-long-rhs");
    for size in SIZES {
        let workload = Workload::new(size);
        workload.check(&workload.run().1);
        group.throughput(Throughput::Elements(size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(size),
            &workload,
            |bencher, workload| {
                bencher.iter(|| black_box(workload.run()));
            },
        );
    }
    group.finish();
}

fn bench_phases(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("resumable-long-rhs-phase");
    for size in SIZES {
        let workload = Workload::new(size);
        let (expected_steps, expected_cst) = workload.run();
        workload.check(&expected_cst);

        let recognized = workload.recognize(workload.lattice());
        assert_eq!(recognized.transitions(), expected_steps);
        assert_eq!(
            workload.traverse(recognized).events(),
            expected_cst.events()
        );

        group.throughput(Throughput::Elements(size as u64));
        // Each iteration builds the preceding phase outside the timer and
        // drops one output afterwards. Only one forest is retained at a time.
        group.bench_function(BenchmarkId::new("prepare", size), |bencher| {
            bencher.iter_batched(
                || (grammar(size), ParseCapProfile::default()),
                |(grammar, caps)| black_box(prepare(grammar, caps)),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("lattice", size), |bencher| {
            bencher.iter_batched(
                || (),
                |()| black_box(workload.lattice()),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("recognize", size), |bencher| {
            bencher.iter_batched(
                || workload.lattice(),
                |lattice| black_box(workload.recognize(lattice)),
                BatchSize::PerIteration,
            );
        });
        group.bench_function(BenchmarkId::new("traverse", size), |bencher| {
            bencher.iter_batched(
                || workload.recognize(workload.lattice()),
                |recognition| black_box(workload.traverse(recognition)),
                BatchSize::PerIteration,
            );
        });
    }
    group.finish();
}

fn bench_variable_width(criterion: &mut Criterion) {
    const SYMBOLS: usize = 192;
    const SOURCE_LIMIT: usize = 256 * 1024;
    let caps = ParseCapProfile::builder()
        .source_bytes(SOURCE_LIMIT)
        .positions(SOURCE_LIMIT + 1)
        .build();
    let workload = Workload::with_caps(SYMBOLS, caps);
    let mut group = criterion.benchmark_group("resumable-variable-width");
    group.throughput(Throughput::Elements(SYMBOLS as u64));
    let (expected_steps, expected) = workload.run();
    for (name, widths) in [
        ("dense", [1, 1]),
        ("mixed", [1, 7]),
        ("sparse", [1_364, 1_366]),
    ] {
        let mut source_len = 0;
        let spans: Vec<_> = (0..SYMBOLS)
            .map(|index| {
                let start = source_len;
                source_len += widths[index % widths.len()];
                (start, source_len)
            })
            .collect();
        let source =
            SourceIdentity::from_digest(source_len, Sha256::digest(vec![b'a'; source_len]).into());
        let run = || {
            let lattice = workload.lattice_from_spans(source, spans.iter().copied());
            let recognized = workload.recognize(lattice);
            (recognized.transitions(), workload.traverse(recognized))
        };
        let (steps, cst) = run();
        workload.check(&cst);
        assert_eq!(steps, expected_steps);
        assert_eq!(cst.transitions(), expected.transitions());
        assert_eq!(cst.forest_nodes(), expected.forest_nodes());
        assert_eq!(cst.packed_edges(), expected.packed_edges());
        let terminals = cst.events().iter().filter_map(|event| match event {
            ForestEvent::Terminal {
                terminal,
                start,
                end,
                ..
            } => Some((*terminal, *start, *end)),
            ForestEvent::Production { .. } => None,
        });
        assert!(
            terminals.eq(spans
                .iter()
                .copied()
                .map(|(start, end)| (TerminalId(0), start, end)))
        );
        group.bench_function(name, |bencher| bencher.iter(|| black_box(run())));
    }
    group.finish();
}

fn right_recursive_list() -> PreparedGrammar<Tok> {
    let list = NonterminalId(0);
    let terminal = RawSymbol::Terminal(TerminalId(0));
    PreparedGrammar::new(
        list,
        Box::new([PreparedTerminal::normal(TerminalKey::new(Box::from(*b"a")))]),
        Box::new([
            RawProduction {
                lhs: list,
                rhs: Box::new([terminal, RawSymbol::Nonterminal(list)]),
            },
            RawProduction {
                lhs: list,
                rhs: Box::new([terminal]),
            },
        ]),
        Box::new([]),
        Box::new([]),
    )
}

fn bench_right_recursion(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("resumable-right-recursive");
    let caps = ParseCapProfile::default();
    let mut low_size_work = None;
    for size in [32, 128] {
        let workload = Workload::with_grammar(size, caps.clone(), right_recursive_list());
        let ordinary = workload.recognize_with_leo(workload.lattice(), Some(LeoMode::Disabled));
        let optimized = workload.recognize(workload.lattice());
        let optimized_steps = optimized.transitions();
        assert!(optimized.accepted() && ordinary.accepted());
        assert!(optimized.leo_completions() > 0);
        assert_eq!(ordinary.leo_completions(), 0);
        assert!(optimized_steps < ordinary.transitions());
        if let Some(previous) = low_size_work.replace(optimized_steps) {
            assert!(optimized_steps <= 5 * previous);
        }
        let default_events = workload.traverse(optimized);
        let ordinary_events = workload.traverse(ordinary);
        assert_eq!(default_events.derivations(), 1);
        assert_eq!(ordinary_events.derivations(), 1);
        assert!(!default_events.overflowed() && !ordinary_events.overflowed());
        assert_eq!(default_events.events(), ordinary_events.events());

        group.throughput(Throughput::Elements(size as u64));
        for (name, mode) in [("default", None), ("ordinary", Some(LeoMode::Disabled))] {
            group.bench_function(BenchmarkId::new(name, size), |bencher| {
                bencher.iter(|| {
                    let recognized = workload.recognize_with_leo(workload.lattice(), mode);
                    black_box(workload.traverse(recognized))
                });
            });
        }
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_resumable,
    bench_phases,
    bench_variable_width,
    bench_right_recursion,
    resumable_outcomes::bench_outcomes
);
criterion_main!(benches);

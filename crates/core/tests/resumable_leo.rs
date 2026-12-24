// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedTokenLatticeBuilder, ForestCardinality, ForestClassificationSession, ForestEvent,
    ForestTraversalSession, LeoMode, NonterminalId, ParseCapProfile, PrepareSession,
    PreparedGrammar, PreparedTerminal, PreparedTextLanguage, RawProduction, RawSymbol, Recognition,
    ResumeOutcome, SourceIdentity, TerminalId, TerminalKey, TerminalOutcome, TextParseSession,
    TokenEdge,
};
use earley_parsing_core::parser::resumable::{
    RecognitionDisposition, RecognitionStrategy, RecoveryEdit, ResourceFailure, ResourceKind,
    TerminalRole,
};
use proptest::prelude::*;
use std::{collections::HashMap, num::NonZeroU32, sync::Arc};

const LIST: NonterminalId = NonterminalId(0);
const ATOM: NonterminalId = NonterminalId(1);
const TERMINAL: TerminalId = TerminalId(0);

fn grammar(nullable: bool, ambiguous: bool, cyclic: bool) -> PreparedGrammar<u8> {
    let atom = RawSymbol::Nonterminal(ATOM);
    let list = RawSymbol::Nonterminal(LIST);
    let terminal = RawSymbol::Terminal(TERMINAL);
    let mut productions = vec![
        RawProduction {
            lhs: LIST,
            rhs: Box::new([atom, list]),
        },
        RawProduction {
            lhs: LIST,
            rhs: if nullable {
                Box::new([])
            } else {
                Box::new([atom])
            },
        },
        RawProduction {
            lhs: ATOM,
            rhs: Box::new([terminal]),
        },
    ];
    if ambiguous {
        productions.push(RawProduction {
            lhs: ATOM,
            rhs: Box::new([terminal]),
        });
    }
    if cyclic {
        productions.push(RawProduction {
            lhs: ATOM,
            rhs: Box::new([atom]),
        });
    }
    PreparedGrammar::new(
        LIST,
        Box::new([PreparedTerminal::normal(TerminalKey::new(Box::from(*b"a")))]),
        productions.into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    )
}

const fn fuel(size: u32) -> NonZeroU32 {
    NonZeroU32::new(size).expect("positive fuel")
}

fn prepare(grammar: PreparedGrammar<u8>, caps: &ParseCapProfile) -> Arc<PreparedTextLanguage<u8>> {
    let mut session = PrepareSession::new(grammar, caps.clone());
    loop {
        match session.resume(fuel(31)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return Arc::new(language.clone()),
            other => panic!("preparation failed: {other:?}"),
        }
    }
}

fn recognize(
    language: &Arc<PreparedTextLanguage<u8>>,
    positions: usize,
    edges: impl IntoIterator<Item = (usize, usize)>,
    mode: Option<LeoMode>,
    caps: &ParseCapProfile,
    slice: u32,
) -> Recognition<u8> {
    let mut lattice = BoundedTokenLatticeBuilder::new(
        language,
        SourceIdentity::from_digest(positions, [0; 32]),
        caps.clone(),
    )
    .expect("lattice");
    for (start, end) in edges {
        lattice
            .push(TokenEdge::new(TERMINAL, start, end))
            .expect("canonical edge");
    }
    run_lattice(
        language,
        lattice.finish(),
        mode,
        RecognitionStrategy::Strict,
        caps,
        slice,
    )
    .expect("strict recognition")
}

fn run_lattice(
    language: &Arc<PreparedTextLanguage<u8>>,
    lattice: earley_parsing_core::parser::resumable::BoundedTokenLattice<u8>,
    mode: Option<LeoMode>,
    strategy: RecognitionStrategy,
    caps: &ParseCapProfile,
    slice: u32,
) -> Result<Recognition<u8>, ResourceFailure> {
    let mut session = TextParseSession::builder()
        .language(Arc::clone(language))
        .lattice(lattice)
        .caps(caps.clone())
        .strategy(strategy)
        .maybe_leo(mode)
        .build()
        .expect("recognition session");
    loop {
        match session.resume(fuel(slice)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) => break,
            ResumeOutcome::Cancelled => panic!("recognition cancelled"),
        }
    }
    match session.into_terminal().expect("terminal recognition") {
        TerminalOutcome::Completed(value) => Ok(value),
        TerminalOutcome::Failed(error) => Err(error),
        TerminalOutcome::Cancelled => panic!("recognition cancelled"),
    }
}

fn events(
    recognition: Recognition<u8>,
    caps: &ParseCapProfile,
    slice: u32,
) -> Vec<Vec<ForestEvent>> {
    let traversal = ForestTraversalSession::new(recognition, caps.clone()).expect("traversal");
    collect_candidates(traversal, slice)
}

fn collect_candidates(
    mut traversal: ForestTraversalSession<u8>,
    slice: u32,
) -> Vec<Vec<ForestEvent>> {
    loop {
        match traversal.resume(fuel(slice)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(value) => {
                assert!(
                    !value.overflowed(),
                    "bounded fixture fit its candidate limit"
                );
                return value
                    .candidates()
                    .iter()
                    .map(|item| item.events().to_vec())
                    .collect();
            }
            other => panic!("traversal failed: {other:?}"),
        }
    }
}

fn classify(recognition: Recognition<u8>, caps: &ParseCapProfile) -> ForestCardinality {
    let mut session =
        ForestClassificationSession::new(recognition, caps.clone()).expect("classification");
    loop {
        match session.resume(fuel(7)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(value) => return *value,
            other => panic!("classification failed: {other:?}"),
        }
    }
}

fn event_counts(events: Vec<Vec<ForestEvent>>) -> HashMap<Vec<ForestEvent>, usize> {
    let mut counts = HashMap::new();
    for candidate in events {
        *counts.entry(candidate).or_default() += 1;
    }
    counts
}

#[test]
fn strict_default_leo_grows_linearly_for_both_right_recursive_bases() {
    let caps = ParseCapProfile::builder()
        .chart_items(100_000)
        .sppf_nodes(100_000)
        .packed_edges(100_000)
        .total_transitions(2_000_000)
        .build();
    for nullable in [false, true] {
        let language = prepare(grammar(nullable, false, false), &caps);
        let run = |positions, mode| {
            recognize(
                &language,
                positions,
                (0..positions).map(|i| (i, i + 1)),
                mode,
                &caps,
                17,
            )
        };
        let short = run(32, None);
        let long = run(128, None);
        let ordinary = run(128, Some(LeoMode::Disabled));
        assert!(short.accepted() && long.accepted() && ordinary.accepted());
        assert_eq!(long, run(128, Some(LeoMode::Enabled)));
        assert!(short.leo_completions() > 0 && long.leo_completions() > 0);
        assert_eq!(ordinary.leo_completions(), 0);
        assert_eq!(ordinary.leo_links(), 0);
        assert!(
            long.transitions() <= 5 * short.transitions(),
            "32 symbols used {}, 128 used {}",
            short.transitions(),
            long.transitions(),
        );
        let retained = |result: &Recognition<u8>| {
            result.forest_nodes()
                + result.packed_edges()
                + result.leo_links()
                + result.leo_completions()
        };
        assert!(retained(&long) <= 5 * retained(&short));
        assert!(retained(&long) < retained(&ordinary));
        println!(
            "nullable={nullable} short: {} transitions, {} forest entries; long: {} transitions, {} forest entries; ordinary long: {} transitions, {} forest entries",
            short.transitions(),
            retained(&short),
            long.transitions(),
            retained(&long),
            ordinary.transitions(),
            retained(&ordinary),
        );
        assert!(long.transitions() < ordinary.transitions());
        assert_eq!(events(long, &caps, 13), events(ordinary, &caps, 29));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn strict_leo_preserves_derivation_multisets_and_fuel_order(
        positions in 1..=4_usize,
        nullable in any::<bool>(),
        ambiguous in any::<bool>(),
        cyclic in any::<bool>(),
        mut jumps in proptest::collection::vec(any::<bool>(), 4),
        slice in 2..=59_u32,
    ) {
        let caps = ParseCapProfile::builder().derivation_candidates(4_096).derivation_output(100_000).build();
        let language = prepare(grammar(nullable, ambiguous, cyclic), &caps);
        jumps.truncate(positions);
        let edge_positions = (0..positions).flat_map(|i| {
            let jump = jumps[i] && i + 2 <= positions;
            [(i, i + 1), (i, i + 2)]
                .into_iter()
                .filter(move |&(start, end)| end == start + 1 || jump)
        });
        let edges: Vec<_> = edge_positions.collect();
        let plain = recognize(&language, positions, edges.iter().copied(), Some(LeoMode::Disabled), &caps, slice);
        let optimized = recognize(&language, positions, edges.iter().copied(), None, &caps, slice);
        let minimal = recognize(&language, positions, edges.iter().copied(), None, &caps, 1);
        prop_assert_eq!(plain.accepted(), optimized.accepted());
        prop_assert_eq!(classify(plain.clone(), &caps), classify(optimized.clone(), &caps));
        let candidates = events(optimized.clone(), &caps, slice);
        prop_assert_eq!(&candidates, &events(minimal, &caps, 1));
        let output = candidates.first().map_or(0, Vec::len);
        let select_caps = ParseCapProfile::builder()
            .derivation_candidates(0)
            .derivation_output(output)
            .build();
        let session = ForestTraversalSession::first(optimized, select_caps).expect("selection");
        let selected = collect_candidates(session, slice);
        prop_assert_eq!(selected.first(), candidates.first());
        prop_assert_eq!(event_counts(events(plain, &caps, 1)), event_counts(candidates));
    }
}

fn recovery_grammar() -> PreparedGrammar<u8> {
    let start = NonterminalId(2);
    let normal_end = TerminalId(1);
    let inserted_end = TerminalId(2);
    let list = RawSymbol::Nonterminal(LIST);
    let letter = RawSymbol::Terminal(TERMINAL);
    PreparedGrammar::new(
        start,
        Box::new([
            PreparedTerminal::normal(TerminalKey::new(Box::from(*b"a"))),
            PreparedTerminal::normal(TerminalKey::new(Box::from(*b"!"))),
            PreparedTerminal::recovery(
                TerminalKey::new(Box::from(*b"insert-end")),
                RecoveryEdit::InsertMissing,
            ),
        ]),
        Box::new([
            RawProduction {
                lhs: start,
                rhs: Box::new([list, RawSymbol::Terminal(normal_end)]),
            },
            RawProduction {
                lhs: start,
                rhs: Box::new([list, RawSymbol::Terminal(inserted_end)]),
            },
            RawProduction {
                lhs: LIST,
                rhs: Box::new([letter, list]),
            },
            RawProduction {
                lhs: LIST,
                rhs: Box::new([letter]),
            },
        ]),
        Box::new([]),
        Box::new([]),
    )
}

#[test]
fn leo_is_strict_only_and_strict_then_recovery_uses_one_fuel_budget() {
    let caps = ParseCapProfile::default();
    let normal_end = TerminalId(1);
    let inserted_end = TerminalId(2);
    let language = prepare(recovery_grammar(), &caps);
    let count = 64;
    for ending in [Some(normal_end), Some(inserted_end), None] {
        let length = count + usize::from(ending == Some(normal_end));
        let mut lattice = BoundedTokenLatticeBuilder::new(
            &language,
            SourceIdentity::from_digest(length, [8; 32]),
            caps.clone(),
        )
        .expect("lattice");
        for i in 0..count {
            lattice
                .push(TokenEdge::new(TERMINAL, i, i + 1))
                .expect("letter");
        }
        if let Some(end) = ending {
            lattice
                .push(TokenEdge::new(end, count, length))
                .expect("ending");
        }
        let lattice = lattice.finish();
        let both = RecognitionStrategy::StrictThenRecovery;
        let recovery = RecognitionStrategy::Recovery;
        let run = |mode, strategy, profile: &ParseCapProfile, slice| {
            run_lattice(&language, lattice.clone(), mode, strategy, profile, slice)
        };
        let ordinary_recovery =
            run(Some(LeoMode::Disabled), recovery, &caps, 17).expect("ordinary recovery");
        let default_recovery = run(None, recovery, &caps, 1).expect("default recovery");
        assert_eq!(default_recovery, ordinary_recovery);
        assert_eq!(default_recovery.leo_completions(), 0);

        let result = run(None, both, &caps, 13).expect("cumulative recognition");
        let plain = run(Some(LeoMode::Disabled), both, &caps, 1).expect("ordinary recognition");
        assert!(result.leo_completions() > 0);
        assert_eq!(
            result.clone().into_disposition(),
            plain.clone().into_disposition()
        );
        let outcome = result.clone().into_disposition();
        match ending {
            Some(end) if end == normal_end => {
                assert_eq!(outcome, RecognitionDisposition::AcceptedStrict);
            }
            Some(_) => assert!(matches!(
                outcome,
                RecognitionDisposition::AcceptedAfterRecovery { .. }
            )),
            None => assert!(matches!(
                outcome,
                RecognitionDisposition::RejectedAfterRecovery { .. }
            )),
        }
        let need = result.transitions();
        let enough = ParseCapProfile::builder().total_transitions(need).build();
        let short = ParseCapProfile::builder()
            .total_transitions(need - 1)
            .build();
        assert_eq!(
            result,
            run(None, both, &enough, 1).expect("exact work allowance")
        );
        let error = run(None, both, &short, 29).expect_err("one fewer transition");
        assert_eq!(error.resource, ResourceKind::Transitions);
        assert_eq!(error.consumed, need - 1);

        let derivations = events(result, &caps, 11);
        assert_eq!(derivations, events(plain, &caps, 7));
        if ending == Some(inserted_end) {
            assert!(derivations[0].contains(&ForestEvent::Terminal {
                terminal: inserted_end,
                role: TerminalRole::Recovery(RecoveryEdit::InsertMissing),
                start: count,
                end: count,
            }));
        }
    }
}

#[test]
fn leo_records_share_recognition_and_traversal_forest_caps() {
    let broad = ParseCapProfile::default();
    let language = prepare(grammar(true, false, false), &broad);
    let count = 32;
    let mut builder = BoundedTokenLatticeBuilder::new(
        &language,
        SourceIdentity::from_digest(count, [6; 32]),
        broad.clone(),
    )
    .expect("lattice");
    for i in 0..count {
        builder
            .push(TokenEdge::new(TERMINAL, i, i + 1))
            .expect("letter");
    }
    let lattice = builder.finish();
    let run = |profile: &ParseCapProfile| {
        run_lattice(
            &language,
            lattice.clone(),
            None,
            RecognitionStrategy::Strict,
            profile,
            11,
        )
    };
    let recognized = run(&broad).expect("uncapped recognition");
    assert!(recognized.leo_links() > 0 && recognized.leo_completions() > 0);
    let nodes = recognized.forest_nodes() + recognized.leo_links();
    let packed = recognized.packed_edges() + recognized.leo_completions();
    let exact = ParseCapProfile::builder()
        .sppf_nodes(nodes)
        .packed_edges(packed)
        .build();
    assert_eq!(recognized, run(&exact).expect("exact packed forest cap"));
    ForestTraversalSession::new(recognized.clone(), exact.clone()).expect("exact traversal cap");
    ForestClassificationSession::new(recognized.clone(), exact).expect("exact classification cap");
    for (profile, resource, limit) in [
        (
            ParseCapProfile::builder().sppf_nodes(nodes - 1).build(),
            ResourceKind::SppfNodes,
            nodes - 1,
        ),
        (
            ParseCapProfile::builder().packed_edges(packed - 1).build(),
            ResourceKind::PackedEdges,
            packed - 1,
        ),
    ] {
        let recognition_error = run(&profile).expect_err("recognition rejects one fewer record");
        assert_eq!(recognition_error.resource, resource);
        assert_eq!(recognition_error.limit, limit);
        let traversal_error = ForestTraversalSession::new(recognized.clone(), profile.clone())
            .expect_err("traversal rejects a larger handed-off forest");
        assert_eq!(
            (traversal_error.resource, traversal_error.limit),
            (resource, limit)
        );
        let classification_error = ForestClassificationSession::new(recognized.clone(), profile)
            .expect_err("classification rejects a larger handed-off forest");
        assert_eq!(
            (classification_error.resource, classification_error.limit),
            (resource, limit)
        );
    }
}

#[test]
fn a_single_eligible_waiter_keeps_the_ordinary_transition_count() {
    let tail = NonterminalId(2);
    let t = RawSymbol::Terminal(TERMINAL);
    let list = RawSymbol::Nonterminal(LIST);
    let item = RawSymbol::Nonterminal(ATOM);
    let caps = ParseCapProfile::default();
    let language = prepare(
        PreparedGrammar::new(
            LIST,
            Box::new([PreparedTerminal::normal(TerminalKey::new(Box::from(*b"a")))]),
            Box::new([
                RawProduction {
                    lhs: LIST,
                    rhs: Box::new([list, item, t]),
                },
                RawProduction {
                    lhs: LIST,
                    rhs: Box::new([item, t]),
                },
                RawProduction {
                    lhs: ATOM,
                    rhs: Box::new([t, RawSymbol::Nonterminal(tail)]),
                },
                RawProduction {
                    lhs: tail,
                    rhs: Box::new([t]),
                },
            ]),
            Box::new([]),
            Box::new([]),
        ),
        &caps,
    );
    let count = 96;
    let run = |mode| {
        recognize(
            &language,
            count,
            (0..count).map(|i| (i, i + 1)),
            mode,
            &caps,
            13,
        )
    };
    let default = run(None);
    assert!(default.accepted());
    assert_eq!(default.leo_completions(), 0);
    assert_eq!(default, run(Some(LeoMode::Disabled)));
}

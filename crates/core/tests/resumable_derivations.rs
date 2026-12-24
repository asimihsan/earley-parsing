#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedTokenLatticeBuilder, ForestEvent, ForestTraversalSession, NonterminalId,
    ParseCapProfile, PrepareSession, PreparedGrammar, PreparedTerminal, PreparedTextLanguage,
    ProductionBoundary, RawProduction, RawSymbol, ResumeOutcome, SourceIdentity, TerminalId,
    TerminalKey, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use std::num::NonZeroU32;
use std::sync::Arc;

fn grammar() -> PreparedGrammar<Tok> {
    PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        vec![
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            },
        ]
        .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    )
}

fn cyclic_grammar() -> PreparedGrammar<Tok> {
    PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        vec![
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Nonterminal(NonterminalId(0))].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            },
        ]
        .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    )
}

fn nested_grammar() -> PreparedGrammar<Tok> {
    PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        vec![
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![
                    RawSymbol::Nonterminal(NonterminalId(1)),
                    RawSymbol::Nonterminal(NonterminalId(1)),
                ]
                .into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            },
        ]
        .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    )
}

fn prepare() -> PreparedTextLanguage<Tok> {
    prepare_grammar(grammar())
}

fn prepare_grammar(grammar: PreparedGrammar<Tok>) -> PreparedTextLanguage<Tok> {
    let mut session = PrepareSession::new(grammar, ParseCapProfile::default());
    loop {
        match session.resume(NonZeroU32::new(11).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn prepare_cyclic() -> PreparedTextLanguage<Tok> {
    let mut session = PrepareSession::new(cyclic_grammar(), ParseCapProfile::default());
    loop {
        match session.resume(NonZeroU32::new(11).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn prepare_nested() -> PreparedTextLanguage<Tok> {
    let mut session = PrepareSession::new(nested_grammar(), ParseCapProfile::default());
    loop {
        match session.resume(NonZeroU32::new(11).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn recognition(
    language: &PreparedTextLanguage<Tok>,
    caps: ParseCapProfile,
) -> earley_parsing_core::parser::resumable::Recognition<Tok> {
    let source = SourceIdentity::from_digest(1, [5; 32]);
    let mut builder =
        BoundedTokenLatticeBuilder::new(language, source, caps.clone()).expect("lattice builder");
    builder
        .push(TokenEdge::new(TerminalId(0), 0, 1))
        .expect("lattice edge");
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(builder.finish())
        .caps(caps)
        .build()
        .expect("parse session");
    loop {
        match session.resume(NonZeroU32::new(1).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return match session.into_terminal().expect("terminal session") {
                    TerminalOutcome::Completed(value) => value,
                    other => panic!("recognition failed: {other:?}"),
                };
            }
        }
    }
}

fn nested_recognition(
    language: &PreparedTextLanguage<Tok>,
    caps: ParseCapProfile,
) -> earley_parsing_core::parser::resumable::Recognition<Tok> {
    let source = SourceIdentity::from_digest(2, [6; 32]);
    let mut builder =
        BoundedTokenLatticeBuilder::new(language, source, caps.clone()).expect("lattice builder");
    builder
        .push(TokenEdge::new(TerminalId(0), 0, 1))
        .expect("first lattice edge");
    builder
        .push(TokenEdge::new(TerminalId(0), 1, 2))
        .expect("second lattice edge");
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(builder.finish())
        .caps(caps)
        .build()
        .expect("parse session");
    loop {
        match session.resume(NonZeroU32::new(1).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return match session.into_terminal().expect("terminal session") {
                    TerminalOutcome::Completed(value) => value,
                    other => panic!("recognition failed: {other:?}"),
                };
            }
        }
    }
}

fn traverse(
    recognition: earley_parsing_core::parser::resumable::Recognition<Tok>,
    caps: ParseCapProfile,
) -> earley_parsing_core::parser::resumable::BoundedCst<Tok> {
    traverse_with_fuel(recognition, caps, 1)
}

fn traverse_with_fuel(
    recognition: earley_parsing_core::parser::resumable::Recognition<Tok>,
    caps: ParseCapProfile,
    fuel: u32,
) -> earley_parsing_core::parser::resumable::BoundedCst<Tok> {
    let mut session = ForestTraversalSession::new(recognition, caps).expect("traversal");
    loop {
        match session.resume(NonZeroU32::new(fuel).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return match session.into_terminal().expect("terminal session") {
                    TerminalOutcome::Completed(value) => value,
                    other => panic!("traversal failed: {other:?}"),
                };
            }
        }
    }
}

#[test]
fn ambiguous_forest_returns_two_distinct_owned_candidates() {
    let language = prepare();
    let result = traverse(
        recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    );
    assert_eq!(result.derivations(), 2);
    assert!(!result.overflowed());
    assert_ne!(result.candidates()[0], result.candidates()[1]);
    assert!(matches!(
        result.candidates()[0].events()[0],
        ForestEvent::Production { .. }
    ));

    assert!(result.candidates().iter().all(|candidate| {
        candidate
            .events()
            .iter()
            .any(|event| matches!(event, ForestEvent::Terminal { .. }))
    }));

    let candidates_ptr = result.candidates().as_ptr();
    let expected_buffers = result
        .candidates()
        .iter()
        .map(|candidate| (candidate.events().as_ptr(), candidate.events().len()))
        .collect::<Vec<_>>();
    let candidates = result.into_candidates();
    assert_eq!(candidates.as_ptr(), candidates_ptr);
    assert_eq!(candidates.len(), expected_buffers.len());
    for (candidate, (events_ptr, events_len)) in candidates.into_iter().zip(expected_buffers) {
        let events = candidate.into_events();
        assert_eq!(events.as_ptr(), events_ptr);
        assert_eq!(events.len(), events_len);
    }
}

#[test]
fn candidate_cap_reports_explicit_overflow_after_prefix() {
    let language = prepare();
    let caps = ParseCapProfile::builder().derivation_candidates(1).build();
    let result = traverse(recognition(&language, caps.clone()), caps);
    assert_eq!(result.derivations(), 1);
    assert!(result.overflowed());
}

#[test]
fn nonempty_completion_preserves_shared_waiter_order() {
    let production = |lhs, symbol| RawProduction {
        lhs: NonterminalId(lhs),
        rhs: Box::new([symbol]),
    };
    let nonterminal = |id| RawSymbol::Nonterminal(NonterminalId(id));
    // S -> P | Q, P -> A, Q -> A, A -> a. P and Q share the same
    // waiter index key when A completes over the nonempty span.
    let language = prepare_grammar(PreparedGrammar::new(
        NonterminalId(0),
        Box::new([PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]),
        Box::new([
            production(0, nonterminal(1)),
            production(0, nonterminal(2)),
            production(1, nonterminal(3)),
            production(2, nonterminal(3)),
            production(3, RawSymbol::Terminal(TerminalId(0))),
        ]),
        Box::new([]),
        Box::new([]),
    ));
    let full = traverse(
        recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    );
    let opening_productions: Vec<Vec<_>> = full
        .candidates()
        .iter()
        .map(|candidate| {
            candidate
                .events()
                .iter()
                .filter_map(|event| match event {
                    ForestEvent::Production {
                        production,
                        boundary: ProductionBoundary::Open,
                        start: 0,
                        end: 1,
                    } => Some(*production),
                    _ => None,
                })
                .collect()
        })
        .collect();
    assert_eq!(opening_productions, [vec![0, 2, 4], vec![1, 3, 4]]);
    let capped = ParseCapProfile::builder().derivation_candidates(1).build();
    let first = traverse(recognition(&language, capped.clone()), capped);
    assert!(first.overflowed());
    assert_eq!(first.candidates(), &full.candidates()[..1]);
}

#[test]
fn fuel_partition_preserves_candidate_sequences() {
    let language = prepare();
    let one = traverse(
        recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    );
    let many = traverse_with_fuel(
        recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
        17,
    );
    assert_eq!(one.candidates(), many.candidates());
}

#[test]
fn cyclic_forest_is_rejected_or_completed_without_hanging() {
    let language = prepare_cyclic();
    let result = traverse(
        recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    );
    assert!(result.derivations() <= ParseCapProfile::default().derivation_candidates());
}

#[test]
fn nested_sibling_ambiguity_preserves_the_cross_product() {
    let language = prepare_nested();
    let result = traverse(
        nested_recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    );
    let partitioned = traverse_with_fuel(
        nested_recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
        3,
    );
    assert_eq!(result.derivations(), 4);
    assert_eq!(result.candidates(), partitioned.candidates());
    assert_eq!(result.events().len(), result.candidates()[0].events().len());
    assert!(result.candidates().iter().all(|candidate| {
        candidate
            .events()
            .iter()
            .filter(|event| matches!(event, ForestEvent::Terminal { .. }))
            .count()
            == 2
    }));
    for (index, candidate) in result.candidates().iter().enumerate() {
        for other in result.candidates().iter().skip(index + 1) {
            assert_ne!(candidate, other);
        }
    }
}

#[test]
fn cumulative_event_budget_is_distinct_from_candidate_count() {
    let language = prepare_nested();
    let recognition = nested_recognition(&language, ParseCapProfile::default());
    let forest_nodes = recognition.forest_nodes();
    let caps = ParseCapProfile::builder()
        .derivation_candidates(4)
        .derivation_output(15)
        .sppf_nodes(forest_nodes)
        .build();
    let mut session = ForestTraversalSession::new(recognition, caps).expect("traversal");
    loop {
        match session.resume(NonZeroU32::new(3).expect("fuel")) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Failed(error) => {
                assert_eq!(
                    error.resource,
                    earley_parsing_core::parser::resumable::ResourceKind::DerivationOutput
                );
                assert_eq!(error.limit, 15);
                assert_eq!(error.consumed, 8);
                assert_eq!(error.requested, 8);
                break;
            }
            ResumeOutcome::Completed(_) => panic!("event budget should fail before completion"),
            ResumeOutcome::Cancelled => panic!("traversal cancelled"),
        }
    }
}

#[test]
fn cancellation_is_idempotent_and_terminal() {
    let language = prepare();
    let mut session = ForestTraversalSession::new(
        recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    )
    .expect("traversal");
    assert!(matches!(
        session.resume(NonZeroU32::new(1).expect("fuel")),
        ResumeOutcome::Yielded { .. }
    ));
    session.cancel();
    session.cancel();
    assert!(matches!(
        session.resume(NonZeroU32::new(1).expect("fuel")),
        ResumeOutcome::Cancelled
    ));
    assert!(matches!(
        session.into_terminal().expect("terminal"),
        TerminalOutcome::Cancelled
    ));
}

#[test]
fn transition_failure_is_terminal_and_retains_the_live_work_state() {
    let language = prepare();
    let caps = ParseCapProfile::builder().total_transitions(1).build();
    let mut session =
        ForestTraversalSession::new(recognition(&language, ParseCapProfile::default()), caps)
            .expect("traversal");
    assert!(matches!(
        session.resume(NonZeroU32::new(2).expect("fuel")),
        ResumeOutcome::Failed(error) if error.resource == earley_parsing_core::parser::resumable::ResourceKind::Transitions
    ));
    assert!(matches!(
        session.into_terminal().expect("terminal"),
        TerminalOutcome::Failed(error) if error.resource == earley_parsing_core::parser::resumable::ResourceKind::Transitions
    ));
}

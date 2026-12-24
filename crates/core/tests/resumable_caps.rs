#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedCst, BoundedTokenLattice, BoundedTokenLatticeBuilder, ForestTraversalSession,
    LatticeInputError, NonterminalId, ParseCapProfile, PreparationFailure, PrepareSession,
    PreparedGrammar, PreparedTerminal, PreparedTextLanguage, RawCohort, RawProduction, RawSymbol,
    Recognition, ResourceFailure, ResourceKind, ResumeOutcome, SessionConstructionError,
    SourceIdentity, TerminalId, TerminalKey, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use proptest::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

const fn fuel(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("test fuel is non-zero")
}

#[test]
fn cap_builder_preserves_the_full_default_profile() {
    let explicit = ParseCapProfile::builder()
        .source_bytes(4_096)
        .productions(2_048)
        .total_rhs_symbols(16_384)
        .terminals(512)
        .cohorts(512)
        .total_cohort_members(8_192)
        .prepared_index_entries(8_192)
        .prepared_identity_bytes(16_384)
        .lattice_edges(8_192)
        .positions(4_097)
        .total_transitions(100_000)
        .chart_items(20_000)
        .sppf_nodes(20_000)
        .packed_edges(40_000)
        .traversal_tasks(20_000)
        .traversal_choices(20_000)
        .traversal_frames(20_000)
        .traversal_active(20_000)
        .derivation_output(4_096)
        .derivation_candidates(4)
        .build();
    assert_eq!(ParseCapProfile::builder().build(), explicit);
    assert_eq!(ParseCapProfile::default(), explicit);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn cap_builder_override_order_preserves_source_admission(
        limit in 0..=192_usize,
        len in 0..=192_usize,
        transitions in 0..=256_usize,
    ) {
        let caps = ParseCapProfile::builder()
            .source_bytes(limit)
            .total_transitions(transitions)
            .build();
        let reversed = ParseCapProfile::builder()
            .total_transitions(transitions)
            .source_bytes(limit)
            .build();
        prop_assert_eq!(&caps, &reversed);
        prop_assert_eq!(caps.total_transitions(), transitions);
        let language = prepared(grammar(false, Box::new([]), &[]));
        let result = BoundedTokenLatticeBuilder::new(
            &language,
            SourceIdentity::from_digest(len, [0; 32]),
            caps,
        );
        if len <= limit {
            prop_assert!(result.is_ok());
        } else {
            let failure = result.expect_err("above the source cap");
            prop_assert_eq!(failure.resource, ResourceKind::SourceBytes);
            prop_assert_eq!(failure.limit, limit);
            prop_assert_eq!(failure.consumed, 0);
            prop_assert_eq!(failure.requested, len);
        }
    }
}

fn grammar(ambiguous: bool, cohorts: Box<[RawCohort]>, policy: &[u8]) -> PreparedGrammar<Tok> {
    let count = if ambiguous { 2 } else { 1 };
    PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        (0..count)
            .map(|_| RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        cohorts,
        Box::from(policy),
    )
}

fn run_preparation(
    raw: PreparedGrammar<Tok>,
    caps: ParseCapProfile,
) -> (
    TerminalOutcome<PreparedTextLanguage<Tok>, PreparationFailure>,
    usize,
) {
    let mut session = PrepareSession::new(raw, caps);
    let mut calls = 0;
    loop {
        calls += 1;
        match session.resume(fuel(1)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return (
                    session.into_terminal().expect("terminal preparation"),
                    calls,
                );
            }
        }
    }
}

fn prepared(raw: PreparedGrammar<Tok>) -> PreparedTextLanguage<Tok> {
    match run_preparation(raw, ParseCapProfile::default()).0 {
        TerminalOutcome::Completed(language) => language,
        other => panic!("preparation failed: {other:?}"),
    }
}

fn preparation_resource(raw: PreparedGrammar<Tok>, caps: ParseCapProfile) -> ResourceFailure {
    match run_preparation(raw, caps).0 {
        TerminalOutcome::Failed(PreparationFailure::Resource(error)) => error,
        other => panic!("expected preparation resource failure: {other:?}"),
    }
}

fn lattice(
    language: &PreparedTextLanguage<Tok>,
    caps: ParseCapProfile,
) -> Result<BoundedTokenLattice<Tok>, LatticeInputError> {
    let mut builder =
        BoundedTokenLatticeBuilder::new(language, SourceIdentity::from_digest(1, [3; 32]), caps)
            .map_err(LatticeInputError::Resource)?;
    builder.push(TokenEdge::new(TerminalId(0), 0, 1))?;
    Ok(builder.finish())
}

fn recognition(
    language: &PreparedTextLanguage<Tok>,
    caps: ParseCapProfile,
) -> Result<TerminalOutcome<Recognition<Tok>, ResourceFailure>, SessionConstructionError> {
    let input = lattice(language, ParseCapProfile::default())
        .expect("default lattice is within every normal cap");
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(input)
        .caps(caps)
        .build()?;
    loop {
        match session.resume(fuel(37)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return Ok(session.into_terminal().expect("terminal recognition"));
            }
        }
    }
}

fn accepted_recognition(
    language: &PreparedTextLanguage<Tok>,
    caps: ParseCapProfile,
) -> Recognition<Tok> {
    match recognition(language, caps).expect("recognition construction") {
        TerminalOutcome::Completed(value) if value.accepted() => value,
        other => panic!("recognition did not accept: {other:?}"),
    }
}

fn traversal(
    recognition: Recognition<Tok>,
    caps: ParseCapProfile,
) -> TerminalOutcome<BoundedCst<Tok>, ResourceFailure> {
    let mut session = ForestTraversalSession::new(recognition, caps).expect("traversal session");
    loop {
        match session.resume(fuel(31)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return session.into_terminal().expect("terminal traversal");
            }
        }
    }
}

#[test]
fn preparation_cardinality_caps_have_exact_boundaries() {
    let one_cohort = vec![RawCohort {
        members: vec![TerminalId(0)].into_boxed_slice(),
    }]
    .into_boxed_slice();

    let cases = [
        (
            ResourceKind::Terminals,
            ParseCapProfile::builder().terminals(0).build(),
        ),
        (
            ResourceKind::Productions,
            ParseCapProfile::builder().productions(0).build(),
        ),
        (
            ResourceKind::RhsSymbols,
            ParseCapProfile::builder().total_rhs_symbols(0).build(),
        ),
        (
            ResourceKind::PreparedIdentityBytes,
            ParseCapProfile::builder()
                .prepared_identity_bytes(0)
                .build(),
        ),
        (
            ResourceKind::PreparedIndexEntries,
            ParseCapProfile::builder().prepared_index_entries(1).build(),
        ),
    ];
    for (resource, caps) in cases {
        let error = preparation_resource(grammar(false, Box::new([]), b""), caps);
        assert_eq!(error.resource, resource);
    }

    assert!(matches!(
        run_preparation(
            grammar(false, Box::new([]), b""),
            ParseCapProfile::builder()
                .terminals(1)
                .productions(1)
                .total_rhs_symbols(1)
                .prepared_identity_bytes(1)
                .prepared_index_entries(2)
                .build()
        )
        .0,
        TerminalOutcome::Completed(_)
    ));

    let cohort_error = preparation_resource(
        grammar(false, one_cohort.clone(), b""),
        ParseCapProfile::builder().cohorts(0).build(),
    );
    assert_eq!(cohort_error.resource, ResourceKind::Cohorts);
    let member_error = preparation_resource(
        grammar(false, one_cohort.clone(), b""),
        ParseCapProfile::builder().total_cohort_members(0).build(),
    );
    assert_eq!(member_error.resource, ResourceKind::CohortMembers);
    assert!(matches!(
        run_preparation(
            grammar(false, one_cohort, b""),
            ParseCapProfile::builder()
                .cohorts(1)
                .total_cohort_members(1)
                .build()
        )
        .0,
        TerminalOutcome::Completed(_)
    ));
}

#[test]
fn preparation_total_fuel_has_an_exact_boundary() {
    let raw = grammar(false, Box::new([]), b"");
    let (_, transitions) = run_preparation(raw.clone(), ParseCapProfile::default());
    assert!(matches!(
        run_preparation(
            raw.clone(),
            ParseCapProfile::builder()
                .total_transitions(transitions)
                .build()
        )
        .0,
        TerminalOutcome::Completed(_)
    ));
    let error = preparation_resource(
        raw,
        ParseCapProfile::builder()
            .total_transitions(transitions - 1)
            .build(),
    );
    assert_eq!(error.resource, ResourceKind::Transitions);
    assert_eq!(error.consumed, transitions - 1);
    assert_eq!(error.requested, 1);
}

#[test]
fn lattice_edge_limit_is_not_an_initial_allocation() {
    let language = prepared(grammar(false, Box::new([]), b""));
    let input = lattice(
        &language,
        ParseCapProfile::builder().lattice_edges(usize::MAX).build(),
    )
    .expect("a one-edge lattice needs space for only one edge");
    assert_eq!(input.edges(), &[TokenEdge::new(TerminalId(0), 0, 1)]);
}

#[test]
fn source_position_and_lattice_edge_caps_are_revalidated() {
    let language = prepared(grammar(false, Box::new([]), b""));
    let overflow = BoundedTokenLatticeBuilder::<Tok>::new(
        &language,
        SourceIdentity::from_digest(usize::MAX, [4; 32]),
        ParseCapProfile::builder()
            .source_bytes(usize::MAX)
            .positions(usize::MAX)
            .build(),
    )
    .expect_err("source length plus sentinel position must not saturate");
    assert_eq!(overflow.resource, ResourceKind::Positions);
    assert_eq!((overflow.consumed, overflow.requested), (usize::MAX, 1));

    assert!(
        lattice(
            &language,
            ParseCapProfile::builder()
                .source_bytes(1)
                .positions(2)
                .lattice_edges(1)
                .build()
        )
        .is_ok()
    );

    let source = lattice(
        &language,
        ParseCapProfile::builder().source_bytes(0).build(),
    )
    .expect_err("source bytes must be capped");
    assert!(matches!(
        source,
        LatticeInputError::Resource(ResourceFailure {
            resource: ResourceKind::SourceBytes,
            consumed: 0,
            requested: 1,
            ..
        })
    ));
    let positions = lattice(&language, ParseCapProfile::builder().positions(1).build())
        .expect_err("positions must be capped");
    assert!(matches!(
        positions,
        LatticeInputError::Resource(ResourceFailure {
            resource: ResourceKind::Positions,
            consumed: 1,
            requested: 1,
            ..
        })
    ));
    let edges = lattice(
        &language,
        ParseCapProfile::builder().lattice_edges(0).build(),
    )
    .expect_err("lattice edges must be capped");
    assert!(matches!(
        edges,
        LatticeInputError::Resource(ResourceFailure {
            resource: ResourceKind::LatticeEdges,
            consumed: 0,
            requested: 1,
            ..
        })
    ));

    let input = lattice(&language, ParseCapProfile::default()).expect("lattice");
    let error = TextParseSession::builder()
        .language(Arc::new(language))
        .lattice(input)
        .caps(ParseCapProfile::builder().lattice_edges(0).build())
        .build()
        .expect_err("recognition must revalidate its lattice cap");
    assert!(matches!(
        error,
        SessionConstructionError::Resource(ResourceFailure {
            resource: ResourceKind::LatticeEdges,
            ..
        })
    ));
}

#[test]
fn recognition_caps_have_exact_observed_boundaries() {
    let language = prepared(grammar(false, Box::new([]), b""));
    let baseline = accepted_recognition(&language, ParseCapProfile::default());
    let nodes = baseline.forest_nodes();
    let edges = baseline.packed_edges();
    let transitions = baseline.transitions();

    for caps in [
        ParseCapProfile::builder()
            .chart_items(nodes)
            .sppf_nodes(nodes)
            .packed_edges(edges)
            .total_transitions(transitions)
            .build(),
        ParseCapProfile::builder().chart_items(nodes).build(),
        ParseCapProfile::builder().sppf_nodes(nodes).build(),
        ParseCapProfile::builder().packed_edges(edges).build(),
    ] {
        assert!(matches!(
            recognition(&language, caps),
            Ok(TerminalOutcome::Completed(value)) if value.accepted()
        ));
    }

    let failures = [
        (
            ResourceKind::ChartItems,
            ParseCapProfile::builder().chart_items(nodes - 1).build(),
        ),
        (
            ResourceKind::SppfNodes,
            ParseCapProfile::builder()
                .chart_items(nodes)
                .sppf_nodes(nodes - 1)
                .build(),
        ),
        (
            ResourceKind::PackedEdges,
            ParseCapProfile::builder().packed_edges(edges - 1).build(),
        ),
        (
            ResourceKind::Transitions,
            ParseCapProfile::builder()
                .total_transitions(transitions - 1)
                .build(),
        ),
    ];
    for (resource, caps) in failures {
        let outcome = recognition(&language, caps).expect("recognition construction");
        assert!(matches!(
            outcome,
            TerminalOutcome::Failed(ResourceFailure { resource: actual, .. }) if actual == resource
        ));
    }
}

#[test]
fn traversal_candidate_event_and_fuel_caps_have_exact_boundaries() {
    let language = prepared(grammar(true, Box::new([]), b""));
    let baseline = match traversal(
        accepted_recognition(&language, ParseCapProfile::default()),
        ParseCapProfile::default(),
    ) {
        TerminalOutcome::Completed(value) => value,
        other => panic!("baseline traversal failed: {other:?}"),
    };
    let events: usize = baseline
        .candidates()
        .iter()
        .map(|candidate| candidate.events().len())
        .sum();
    let transitions = baseline.transitions();
    assert_eq!(baseline.derivations(), 2);

    let exact = ParseCapProfile::builder()
        .derivation_candidates(2)
        .derivation_output(events)
        .total_transitions(transitions)
        .build();
    assert!(matches!(
        traversal(accepted_recognition(&language, exact.clone()), exact),
        TerminalOutcome::Completed(value) if value.derivations() == 2 && !value.overflowed()
    ));

    let candidate_caps = ParseCapProfile::builder().derivation_candidates(1).build();
    assert!(matches!(
        traversal(
            accepted_recognition(&language, candidate_caps.clone()),
            candidate_caps
        ),
        TerminalOutcome::Completed(value) if value.derivations() == 1 && value.overflowed()
    ));

    let event_caps = ParseCapProfile::builder()
        .derivation_output(events - 1)
        .build();
    assert!(matches!(
        traversal(
            accepted_recognition(&language, event_caps.clone()),
            event_caps
        ),
        TerminalOutcome::Failed(ResourceFailure {
            resource: ResourceKind::DerivationOutput,
            ..
        })
    ));

    let fuel_caps = ParseCapProfile::builder()
        .total_transitions(transitions - 1)
        .build();
    assert!(matches!(
        traversal(
            accepted_recognition(&language, fuel_caps.clone()),
            fuel_caps
        ),
        TerminalOutcome::Failed(ResourceFailure {
            resource: ResourceKind::Transitions,
            ..
        })
    ));
}

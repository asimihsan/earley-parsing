#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::ProductionBoundary::{Close, Open};
use earley_parsing_core::parser::resumable::{
    BoundedCst, BoundedTokenLatticeBuilder, ClassifiedForest, Derivation, ForestCardinality,
    ForestClassificationSession, ForestEvent, ForestTraversalSession, NonterminalId,
    ParseCapProfile, Phase, PrepareSession, PreparedGrammar, PreparedTerminal,
    PreparedTextLanguage, RawProduction, RawSymbol, ResourceFailure, ResourceKind, ResumeOutcome,
    SourceIdentity, TerminalId, TerminalKey, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use proptest::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

const fn fuel(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("test fuel is non-zero")
}

fn language(grammar: PreparedGrammar<Tok>) -> PreparedTextLanguage<Tok> {
    let mut session = PrepareSession::new(grammar, ParseCapProfile::default());
    loop {
        match session.resume(fuel(17)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(value) => return value.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn grammar(rhs_len: usize, ambiguous: bool) -> PreparedGrammar<Tok> {
    let productions = if ambiguous {
        vec![
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Nonterminal(NonterminalId(1))].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: vec![RawSymbol::Terminal(TerminalId(0)); rhs_len].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: vec![RawSymbol::Terminal(TerminalId(0)); rhs_len].into_boxed_slice(),
            },
        ]
    } else {
        vec![RawProduction {
            lhs: NonterminalId(0),
            rhs: vec![RawSymbol::Terminal(TerminalId(0)); rhs_len].into_boxed_slice(),
        }]
    };
    PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        productions.into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    )
}

fn recognition(
    language: &PreparedTextLanguage<Tok>,
    source_len: usize,
    caps: ParseCapProfile,
) -> earley_parsing_core::parser::resumable::Recognition<Tok> {
    recognize_edges(
        language,
        source_len,
        (0..source_len).map(|position| TokenEdge::new(TerminalId(0), position, position + 1)),
        caps,
    )
}

fn recognize_edges(
    language: &PreparedTextLanguage<Tok>,
    source_len: usize,
    edges: impl IntoIterator<Item = TokenEdge<Tok>>,
    caps: ParseCapProfile,
) -> earley_parsing_core::parser::resumable::Recognition<Tok> {
    let mut builder = BoundedTokenLatticeBuilder::new(
        language,
        SourceIdentity::from_digest(source_len, [7; 32]),
        caps.clone(),
    )
    .expect("lattice builder");
    for edge in edges {
        builder.push(edge).expect("lattice edge");
    }
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(builder.finish())
        .caps(caps)
        .build()
        .expect("parse session");
    loop {
        match session.resume(fuel(31)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return match session.into_terminal().expect("terminal recognition") {
                    TerminalOutcome::Completed(value) => value,
                    other => panic!("recognition failed: {other:?}"),
                };
            }
        }
    }
}

fn traversal(
    recognition: earley_parsing_core::parser::resumable::Recognition<Tok>,
    caps: ParseCapProfile,
    fuel_size: u32,
) -> Result<usize, ResourceFailure> {
    let mut session = ForestTraversalSession::new(recognition, caps)?;
    loop {
        match session.resume(fuel(fuel_size)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(value) => {
                return Ok(value.derivations());
            }
            ResumeOutcome::Failed(error) => return Err(error.clone()),
            ResumeOutcome::Cancelled => panic!("traversal cancelled"),
        }
    }
}

fn occurrence_profile(resource: ResourceKind, limit: usize) -> ParseCapProfile {
    let builder = ParseCapProfile::builder();
    match resource {
        ResourceKind::TraversalTasks => builder.traversal_tasks(limit).build(),
        ResourceKind::TraversalChoices => builder.traversal_choices(limit).build(),
        ResourceKind::TraversalFrames => builder.traversal_frames(limit).build(),
        ResourceKind::TraversalActive => builder.traversal_active(limit).build(),
        other => panic!("not a traversal occurrence resource: {other:?}"),
    }
}

fn minimum_cap(
    language: &PreparedTextLanguage<Tok>,
    source_len: usize,
    resource: ResourceKind,
) -> usize {
    for limit in 1..64 {
        let caps = occurrence_profile(resource, limit);
        if traversal(recognition(language, source_len, caps.clone()), caps, 1).is_ok() {
            return limit;
        }
    }
    panic!("no finite traversal cap for {resource:?}");
}

#[test]
fn traversal_occurrence_caps_have_exact_n_and_n_minus_one_boundaries() {
    let language = language(grammar(3, true));
    for resource in [
        ResourceKind::TraversalTasks,
        ResourceKind::TraversalChoices,
        ResourceKind::TraversalFrames,
        ResourceKind::TraversalActive,
    ] {
        let minimum = minimum_cap(&language, 3, resource);
        let exact = occurrence_profile(resource, minimum);
        let below = occurrence_profile(resource, minimum - 1);
        assert!(traversal(recognition(&language, 3, exact.clone()), exact, 1).is_ok());
        let error = traversal(recognition(&language, 3, below.clone()), below, 1)
            .expect_err("N-1 occurrence cap must fail");
        assert_eq!(error.resource, resource);
        assert_eq!(error.limit, minimum - 1);
    }
}

#[test]
fn rejected_forest_needs_zero_traversal_occurrences() {
    let language = language(grammar(1, false));
    let caps = ParseCapProfile::builder()
        .traversal_tasks(0)
        .traversal_choices(0)
        .traversal_frames(0)
        .traversal_active(0)
        .build();
    let rejected = recognition(&language, 0, caps.clone());
    assert!(!rejected.accepted());
    assert_eq!(traversal(rejected, caps, 1), Ok(0));
}

#[test]
fn maximum_output_caps_accept_tiny_and_rejected_forests() {
    let language = language(grammar(1, false));
    let caps = ParseCapProfile::builder()
        .derivation_output(usize::MAX)
        .derivation_candidates(usize::MAX)
        .build();
    for (source_len, expected) in [(1, 1), (0, 0)] {
        let recognized = recognition(&language, source_len, ParseCapProfile::default());
        assert_eq!(traversal(recognized, caps.clone(), 1), Ok(expected));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn output_caps_track_emitted_events_instead_of_reservation(
        rhs_len in 1..=24_usize,
        ambiguous in any::<bool>(),
        fuel_size in 1..=41_u32,
    ) {
        let language = language(grammar(rhs_len, ambiguous));
        let recognized = recognition(&language, rhs_len, ParseCapProfile::default());
        let (candidates, events_per_candidate) = if ambiguous {
            (2, rhs_len + 4)
        } else {
            (1, rhs_len + 2)
        };
        let required = candidates * events_per_candidate;
        let wide = ParseCapProfile::builder()
            .derivation_output(usize::MAX)
            .derivation_candidates(usize::MAX)
            .build();
        let exact = ParseCapProfile::builder().derivation_output(required).build();
        let below = ParseCapProfile::builder().derivation_output(required - 1).build();
        prop_assert_eq!(traversal(recognized.clone(), wide, fuel_size), Ok(candidates));
        prop_assert_eq!(traversal(recognized.clone(), exact, fuel_size), Ok(candidates));
        let (consumed, requested) = if ambiguous {
            (events_per_candidate, events_per_candidate)
        } else {
            (required - 1, 1)
        };
        prop_assert_eq!(
            traversal(recognized, below, fuel_size),
            Err(ResourceFailure {
                phase: Phase::Traversal,
                resource: ResourceKind::DerivationOutput,
                limit: required - 1,
                consumed,
                requested,
            }),
        );
    }
}

#[test]
fn traversal_revalidates_owned_forest_nodes_and_packed_edges() {
    let language = language(grammar(3, false));
    let baseline = recognition(&language, 3, ParseCapProfile::default());
    let nodes = baseline.forest_nodes();
    let edges = baseline.packed_edges();
    assert!(nodes > 0);
    assert!(edges > 0);

    let exact = ForestTraversalSession::new(
        baseline,
        ParseCapProfile::builder()
            .sppf_nodes(nodes)
            .packed_edges(edges)
            .build(),
    );
    assert!(exact.is_ok(), "N forest caps must accept the artifact");

    let node_error = ForestTraversalSession::new(
        recognition(&language, 3, ParseCapProfile::default()),
        ParseCapProfile::builder().sppf_nodes(nodes - 1).build(),
    )
    .expect_err("N-1 SPPF cap must reject the owned artifact");
    assert_eq!(node_error.resource, ResourceKind::SppfNodes);
    assert_eq!(node_error.consumed, nodes);
    assert_eq!(node_error.requested, 0);

    let edge_error = ForestTraversalSession::new(
        recognition(&language, 3, ParseCapProfile::default()),
        ParseCapProfile::builder().packed_edges(edges - 1).build(),
    )
    .expect_err("N-1 packed-edge cap must reject the owned artifact");
    assert_eq!(edge_error.resource, ResourceKind::PackedEdges);
    assert_eq!(edge_error.consumed, edges);
    assert_eq!(edge_error.requested, 0);
}

#[test]
fn active_path_work_scales_with_rule_length() {
    let work = |len, fuel_size| {
        let language = language(grammar(len, false));
        let caps = ParseCapProfile::default();
        let mut session =
            ForestTraversalSession::new(recognition(&language, len, caps.clone()), caps)
                .expect("traversal session");
        loop {
            match session.resume(fuel(fuel_size)) {
                ResumeOutcome::Yielded { .. } => {}
                ResumeOutcome::Completed(value) => {
                    assert_eq!(value.derivations(), 1);
                    assert_eq!(value.events().len(), len + 2);
                    return value.transitions();
                }
                other => panic!("traversal failed: {other:?}"),
            }
        }
    };
    let short = work(48, 1);
    let long = work(192, 23);
    assert_eq!(long, work(192, 1));
    assert!(
        long <= short * 5,
        "48 symbols used {short}, 192 used {long}"
    );
}

fn cyclic_sibling_candidates(siblings: usize, fuel_size: u32) -> Vec<Derivation> {
    let child = RawSymbol::Nonterminal(NonterminalId(1));
    let language = language(PreparedGrammar::new(
        NonterminalId(0),
        Box::new([]),
        Box::new([
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![child; siblings].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: Box::new([child]),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: Box::new([]),
            },
        ]),
        Box::new([]),
        Box::new([]),
    ));
    let caps = ParseCapProfile::builder()
        .derivation_candidates(1 << siblings)
        .build();
    let recognized = recognition(&language, 0, caps.clone());
    let first = classify(recognized.clone(), classification_caps(100_000), &[1])
        .expect("classify the cyclic nullable forest");
    let partitioned = classify(
        recognized.clone(),
        classification_caps(100_000),
        &[fuel_size, 1, 3],
    )
    .expect("classify with varied fuel");
    assert_eq!(first.cardinality(), ForestCardinality::Ambiguous);
    assert_eq!(partitioned.cardinality(), first.cardinality());
    assert_eq!(partitioned.transitions(), first.transitions());
    let below = first.transitions() - 1;
    let error = classify(recognized.clone(), classification_caps(below), &[fuel_size])
        .expect_err("DAG probing and cyclic backtracking share their work cap");
    assert_eq!(error.resource, ResourceKind::Transitions);
    assert_eq!(error.consumed, below);
    let mut session = ForestTraversalSession::new(recognized, caps).expect("traversal session");
    loop {
        match session.resume(fuel(fuel_size)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(value) => {
                assert!(!value.overflowed());
                let selected = select_first(
                    first.into_recognition(),
                    value.events().len(),
                    &[fuel_size, 3],
                )
                .expect("the first finite cyclic choice fits its event cap");
                assert_eq!(selected.events(), value.events());
                assert_eq!(selected.derivations(), 1);
                return value.candidates().to_vec();
            }
            other => panic!("traversal failed: {other:?}"),
        }
    }
}

#[test]
fn cyclic_choices_leave_shared_siblings_available() {
    let candidates = cyclic_sibling_candidates(2, 1);
    assert_eq!(candidates, cyclic_sibling_candidates(2, 29));
    let bare = [(2, Open), (2, Close)];
    let nested = [(1, Open), (2, Open), (2, Close), (1, Close)];
    let expected = [
        [&bare[..], &bare[..]],
        [&nested[..], &bare[..]],
        [&bare[..], &nested[..]],
        [&nested[..], &nested[..]],
    ];
    assert_eq!(candidates.len(), expected.len());
    for (candidate, children) in candidates.iter().zip(expected) {
        let actual: Vec<_> = candidate
            .events()
            .iter()
            .map(|event| match event {
                ForestEvent::Production {
                    production,
                    start: 0,
                    end: 0,
                    boundary,
                } => (*production, *boundary),
                other => panic!("unexpected event: {other:?}"),
            })
            .collect();
        let expected: Vec<_> = std::iter::once((0, Open))
            .chain(children.into_iter().flatten().copied())
            .chain([(0, Close)])
            .collect();
        assert_eq!(actual, expected);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn cyclic_sibling_choices_are_complete_unique_and_fuel_invariant(
        siblings in 1..=5_usize,
        fuel_size in 2..=47_u32,
    ) {
        let candidates = cyclic_sibling_candidates(siblings, 1);
        prop_assert_eq!(candidates.len(), 1 << siblings);
        for (index, candidate) in candidates.iter().enumerate() {
            prop_assert!(candidates[index + 1..].iter().all(|other| other != candidate));
        }
        prop_assert_eq!(candidates, cyclic_sibling_candidates(siblings, fuel_size));
    }
}

#[test]
fn long_rhs_and_shared_dag_are_fuel_partition_invariant() {
    let long_language = language(grammar(7, false));
    let one = traversal(
        recognition(&long_language, 7, ParseCapProfile::default()),
        ParseCapProfile::default(),
        1,
    )
    .expect("long RHS traversal");
    let partitioned = traversal(
        recognition(&long_language, 7, ParseCapProfile::default()),
        ParseCapProfile::default(),
        19,
    )
    .expect("partitioned long RHS traversal");
    assert_eq!(one, partitioned);

    let shared_language = language(grammar(3, true));
    let one = traversal(
        recognition(&shared_language, 3, ParseCapProfile::default()),
        ParseCapProfile::default(),
        1,
    )
    .expect("shared-DAG traversal");
    let partitioned = traversal(
        recognition(&shared_language, 3, ParseCapProfile::default()),
        ParseCapProfile::default(),
        23,
    )
    .expect("partitioned shared-DAG traversal");
    assert_eq!(one, partitioned);
}

fn finish_traversal<'a>(
    session: &'a mut ForestTraversalSession<Tok>,
    partitions: &[u32],
) -> Result<&'a BoundedCst<Tok>, ResourceFailure> {
    for &slice in partitions.iter().cycle() {
        match session.resume(fuel(slice)) {
            ResumeOutcome::Yielded { slice_consumed, .. } => assert_eq!(slice_consumed, slice),
            ResumeOutcome::Completed(_) => break,
            ResumeOutcome::Failed(error) => return Err(error.clone()),
            ResumeOutcome::Cancelled => panic!("unexpected cancellation"),
        }
    }
    match session.resume(NonZeroU32::MIN) {
        ResumeOutcome::Completed(value) => Ok(value),
        other => panic!("expected terminal traversal: {other:?}"),
    }
}

fn select_first(
    recognition: earley_parsing_core::parser::resumable::Recognition<Tok>,
    output_limit: usize,
    partitions: &[u32],
) -> Result<BoundedCst<Tok>, ResourceFailure> {
    let caps = ParseCapProfile::builder()
        .derivation_candidates(0)
        .derivation_output(output_limit)
        .build();
    let mut session = ForestTraversalSession::first(recognition, caps)?;
    finish_traversal(&mut session, partitions)?;
    match session.into_terminal().expect("terminal selection") {
        TerminalOutcome::Completed(value) => Ok(value),
        other => panic!("unexpected terminal selection: {other:?}"),
    }
}

fn classification_caps(transitions: usize) -> ParseCapProfile {
    ParseCapProfile::builder()
        .total_transitions(transitions)
        .derivation_candidates(0)
        .derivation_output(0)
        .build()
}

fn classify(
    recognition: earley_parsing_core::parser::resumable::Recognition<Tok>,
    caps: ParseCapProfile,
    partitions: &[u32],
) -> Result<ClassifiedForest<Tok>, ResourceFailure> {
    let mut session = ForestClassificationSession::new(recognition, caps)?;
    for &slice in partitions.iter().cycle() {
        match session.resume(fuel(slice)) {
            ResumeOutcome::Yielded { slice_consumed, .. } => assert_eq!(slice_consumed, slice),
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) => {
                return match session.into_terminal().expect("terminal classification") {
                    TerminalOutcome::Completed(value) => Ok(value),
                    TerminalOutcome::Failed(error) => Err(error),
                    TerminalOutcome::Cancelled => panic!("unexpected cancellation"),
                };
            }
            ResumeOutcome::Cancelled => panic!("unexpected cancellation"),
        }
    }
    panic!("nonempty fuel partition")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn classification_matches_enumeration_with_no_event_budget(
        rhs_len in 1..=6_usize,
        ambiguous in any::<bool>(),
        two_byte_edge in proptest::collection::vec(any::<bool>(), 0..9),
        partition in proptest::collection::vec(1..=31_u32, 1..8),
    ) {
        let source_len = two_byte_edge.len();
        let language = language(grammar(rhs_len, ambiguous));
        let spans = two_byte_edge.into_iter().enumerate().flat_map(|(start, multi)| {
            [Some(start + 1), (multi && start + 2 <= source_len).then_some(start + 2)]
                .into_iter()
                .flatten()
                .map(move |end| TokenEdge::new(TerminalId(0), start, end))
        });
        let recognition = recognize_edges(&language, source_len, spans, ParseCapProfile::default());
        let mut enumeration = ForestTraversalSession::new(
            recognition.clone(), ParseCapProfile::builder().derivation_candidates(2).build(),
        ).expect("enumeration session");
        let reference = finish_traversal(&mut enumeration, &[7]).expect("enumerate up to two candidates");
        let expected = match reference.derivations() {
            0 => ForestCardinality::Empty,
            1 => ForestCardinality::Unique,
            _ => ForestCardinality::Ambiguous,
        };
        let exact = select_first(recognition.clone(), reference.events().len(), &partition)
            .expect("the event cap fits the chosen candidate");
        prop_assert_eq!(exact.events(), reference.events());
        prop_assert_eq!(exact.derivations(), usize::from(reference.derivations() != 0));
        prop_assert!(!exact.overflowed());
        let single_step = select_first(recognition.clone(), reference.events().len(), &[1])
            .expect("the event cap also fits with one transition per resume");
        prop_assert_eq!(single_step.events(), reference.events());
        prop_assert_eq!(exact.transitions(), single_step.transitions());
        if !reference.events().is_empty() {
            let error = select_first(recognition.clone(), reference.events().len() - 1, &partition)
                .expect_err("one fewer selected event must fail");
            prop_assert_eq!(error.resource, ResourceKind::DerivationOutput);
            prop_assert_eq!(error.consumed, reference.events().len() - 1);
        }
        let first = classify(recognition.clone(), classification_caps(100_000), &[1])
            .expect("classify without output");
        let steps = first.transitions();
        prop_assert_eq!(first.cardinality(), expected);
        prop_assert_eq!(&first.into_recognition(), &recognition);
        let partitioned = classify(recognition.clone(), classification_caps(steps), &partition)
            .expect("the exact work cap passes");
        prop_assert_eq!(partitioned.cardinality(), expected);
        prop_assert_eq!(partitioned.transitions(), steps);
        let error = classify(recognition, classification_caps(steps - 1), &partition)
            .expect_err("one fewer transition must fail");
        prop_assert_eq!(error.resource, ResourceKind::Transitions);
        prop_assert_eq!(error.consumed, steps - 1);
    }
}

#[test]
fn uniqueness_of_a_shared_nullable_dag_needs_no_expanded_events() {
    // A single derivation contains over a million production occurrences,
    // despite each level adding only a single production and two backlinks.
    let levels = 20_u32;
    let productions = (0..=levels)
        .map(|level| RawProduction {
            lhs: NonterminalId(level),
            rhs: if level == levels {
                Box::new([])
            } else {
                Box::new([RawSymbol::Nonterminal(NonterminalId(level + 1)); 2])
            },
        })
        .collect();
    let language = language(PreparedGrammar::new(
        NonterminalId(0),
        Box::new([]),
        productions,
        Box::new([]),
        Box::new([]),
    ));
    let recognition = recognition(&language, 0, ParseCapProfile::default());
    let linear_bound = 8 * (recognition.forest_nodes() + recognition.packed_edges());
    let classified = classify(recognition, classification_caps(linear_bound), &[7, 1, 3])
        .expect("classification work is linear in the forest");
    assert_eq!(classified.cardinality(), ForestCardinality::Unique);
}

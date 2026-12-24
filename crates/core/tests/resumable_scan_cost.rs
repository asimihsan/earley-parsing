#![allow(missing_docs, clippy::expect_used, clippy::panic)]

//! Deterministic recognition work bounds for scanning and completion.

use earley_parsing_core::parser::resumable::{
    BoundedTokenLattice, BoundedTokenLatticeBuilder, ForestEvent, ForestTraversalSession,
    NonterminalId, ParseCapProfile, PrepareSession, PreparedGrammar, PreparedTerminal,
    PreparedTextLanguage, RawProduction, RawSymbol, Recognition, ResumeOutcome, SourceIdentity,
    TerminalId, TerminalKey, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use proptest::prelude::*;
use std::num::NonZeroU32;
use std::sync::Arc;

const FUEL: NonZeroU32 = NonZeroU32::new(4_096).expect("non-zero");

fn caps() -> ParseCapProfile {
    ParseCapProfile::builder()
        .source_bytes(1 << 20)
        .lattice_edges(1 << 20)
        .positions((1 << 20) + 1)
        .total_transitions(usize::MAX)
        .chart_items(1 << 20)
        .sppf_nodes(1 << 20)
        .packed_edges(1 << 20)
        .build()
}

/// `S -> S a | a`: left recursive, so a chart set holds a constant number of items.
fn language() -> PreparedTextLanguage<Tok> {
    let terminal = || RawSymbol::Terminal(TerminalId(0));
    let raw = PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        vec![
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Nonterminal(NonterminalId(0)), terminal()].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![terminal()].into_boxed_slice(),
            },
        ]
        .into_boxed_slice(),
        Box::new([]),
        Box::from(&b""[..]),
    );
    prepare(raw)
}

fn prepare(raw: PreparedGrammar<Tok>) -> PreparedTextLanguage<Tok> {
    let mut session = PrepareSession::new(raw, caps());
    while let ResumeOutcome::Yielded { .. } = session.resume(FUEL) {}
    match session.into_terminal().expect("terminal preparation") {
        TerminalOutcome::Completed(language) => language,
        other => panic!("preparation failed: {other:?}"),
    }
}

fn completion_language(depth: u32) -> PreparedTextLanguage<Tok> {
    // Each link produces a completion over the same nonempty span, but only
    // its immediate parent is waiting for that nonterminal at the origin.
    let productions = (0..depth)
        .map(|index| RawProduction {
            lhs: NonterminalId(index),
            rhs: Box::new([RawSymbol::Nonterminal(NonterminalId(index + 1))]),
        })
        .chain([RawProduction {
            lhs: NonterminalId(depth),
            rhs: Box::new([RawSymbol::Terminal(TerminalId(0))]),
        }])
        .collect();
    prepare(PreparedGrammar::new(
        NonterminalId(0),
        Box::new([PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]),
        productions,
        Box::new([]),
        Box::new([]),
    ))
}

fn transitions(language: &PreparedTextLanguage<Tok>, tokens: usize) -> usize {
    recognize(language, tokens, FUEL).transitions()
}

fn recognize(
    language: &PreparedTextLanguage<Tok>,
    tokens: usize,
    fuel: NonZeroU32,
) -> Recognition<Tok> {
    let mut builder = BoundedTokenLatticeBuilder::new(
        language,
        SourceIdentity::from_digest(tokens, [7; 32]),
        caps(),
    )
    .expect("lattice builder");
    for start in 0..tokens {
        builder
            .push(TokenEdge::new(TerminalId(0), start, start + 1))
            .expect("canonical edge");
    }
    recognize_lattice(language, builder.finish(), fuel)
}

fn recognize_lattice(
    language: &PreparedTextLanguage<Tok>,
    lattice: BoundedTokenLattice<Tok>,
    fuel: NonZeroU32,
) -> Recognition<Tok> {
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(lattice)
        .caps(caps())
        .build()
        .expect("recognition session");
    while let ResumeOutcome::Yielded { .. } = session.resume(fuel) {}
    match session.into_terminal().expect("terminal recognition") {
        TerminalOutcome::Completed(recognition) if recognition.accepted() => recognition,
        other => panic!("recognition did not accept: {other:?}"),
    }
}

fn recognize_offsets(
    language: &PreparedTextLanguage<Tok>,
    offsets: &[usize],
    fuel: NonZeroU32,
) -> Recognition<Tok> {
    let source = SourceIdentity::from_digest(*offsets.last().expect("end offset"), [7; 32]);
    let mut lattice =
        BoundedTokenLatticeBuilder::new(language, source, caps()).expect("lattice builder");
    for (&start, &end) in offsets.iter().zip(offsets.iter().skip(1)) {
        lattice
            .push(TokenEdge::new(TerminalId(0), start, end))
            .expect("spanning terminal");
    }
    recognize_lattice(language, lattice.finish(), fuel)
}

fn normalized_events(
    recognition: Recognition<Tok>,
    offsets: &[usize],
    fuel: NonZeroU32,
) -> Vec<ForestEvent> {
    let mut traversal = ForestTraversalSession::new(recognition, caps()).expect("traversal");
    while let ResumeOutcome::Yielded { .. } = traversal.resume(fuel) {}
    let TerminalOutcome::Completed(cst) = traversal.into_terminal().expect("terminal traversal")
    else {
        panic!("traversal must complete");
    };
    assert_eq!(cst.derivations(), 1);
    let logical = |byte| offsets.binary_search(&byte).expect("boundary in offsets");
    cst.events()
        .iter()
        .map(|event| match *event {
            ForestEvent::Production {
                production,
                start,
                end,
                boundary,
            } => ForestEvent::Production {
                production,
                start: logical(start),
                end: logical(end),
                boundary,
            },
            ForestEvent::Terminal {
                terminal,
                role,
                start,
                end,
            } => ForestEvent::Terminal {
                terminal,
                role,
                start: logical(start),
                end: logical(end),
            },
        })
        .collect()
}

#[test]
fn recognition_work_is_independent_of_unoccupied_byte_offsets() {
    let language = completion_language(1);
    let compact = recognize_offsets(&language, &[0, 1], FUEL);
    let wide = recognize_offsets(&language, &[0, 1 << 18], FUEL);
    assert_eq!(wide.forest_nodes(), compact.forest_nodes());
    assert_eq!(wide.packed_edges(), compact.packed_edges());
    assert_eq!(wide.transitions(), compact.transitions());
}

#[test]
fn later_discovery_of_nearby_offsets_preserves_both_nonnullable_waiters() {
    let terminal = |id| RawSymbol::Terminal(TerminalId(id));
    let child = RawSymbol::Nonterminal(NonterminalId(1));
    let language = prepare(PreparedGrammar::new(
        NonterminalId(0),
        (*b"fnmtl")
            .map(|key| PreparedTerminal::normal(TerminalKey::new(Box::new([key]))))
            .into(),
        Box::new([
            RawProduction {
                lhs: NonterminalId(0),
                rhs: Box::new([terminal(0), child]),
            },
            RawProduction {
                lhs: NonterminalId(0),
                rhs: Box::new([terminal(1), terminal(2), terminal(3), child]),
            },
            RawProduction {
                lhs: NonterminalId(1),
                rhs: Box::new([terminal(4)]),
            },
        ]),
        Box::new([]),
        Box::new([]),
    ));
    let mut lattice = BoundedTokenLatticeBuilder::new(
        &language,
        SourceIdentity::from_digest(101, [0; 32]),
        caps(),
    )
    .expect("lattice");
    for (id, start, end) in [
        (1, 0, 10),
        (0, 0, 100),
        (2, 10, 20),
        (3, 20, 100),
        (4, 100, 101),
    ] {
        lattice
            .push(TokenEdge::new(TerminalId(id), start, end))
            .expect("canonical edge");
    }
    let lattice = lattice.finish();
    let recognition = recognize_lattice(&language, lattice.clone(), NonZeroU32::MIN);
    assert_eq!(recognition, recognize_lattice(&language, lattice, FUEL));
    let mut traversal = ForestTraversalSession::new(recognition, caps()).expect("traversal");
    while let ResumeOutcome::Yielded { .. } = traversal.resume(FUEL) {}
    let TerminalOutcome::Completed(cst) = traversal.into_terminal().expect("terminal traversal")
    else {
        panic!("traversal must complete");
    };
    let terminals: Vec<Vec<_>> = cst
        .candidates()
        .iter()
        .map(|candidate| {
            candidate
                .events()
                .iter()
                .filter_map(|event| match *event {
                    ForestEvent::Terminal {
                        terminal,
                        start,
                        end,
                        ..
                    } => Some((terminal.0, start, end)),
                    ForestEvent::Production { .. } => None,
                })
                .collect()
        })
        .collect();
    assert_eq!(
        terminals,
        [
            vec![(0, 0, 100), (4, 100, 101)],
            vec![(1, 0, 10), (2, 10, 20), (3, 20, 100), (4, 100, 101)],
        ]
    );
}

#[test]
fn recognition_work_is_linear_in_tokens_on_a_linear_grammar() {
    let language = language();
    let small = transitions(&language, 256);
    let large = transitions(&language, 1_024);
    // Four times the input: linear work is about 4x. Scanning every lattice
    // edge from every position made it about 16x.
    assert!(
        large <= 5 * small,
        "recognition work grew superlinearly: {small} transitions for 256 tokens, \
         {large} for 1024"
    );
}

#[test]
fn completion_work_is_linear_in_the_number_of_distinct_waiters() {
    let small = transitions(&completion_language(64), 1);
    let large = transitions(&completion_language(256), 1);
    assert!(
        large <= 5 * small,
        "completion used {small} transitions at depth 64 and {large} at depth 256"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn wide_scan_fanout_preserves_the_unique_eof_derivation(
        width in 128..=512_usize,
        stride in 1..=64_usize,
        batch in 2..=61_u32,
    ) {
        let language = completion_language(1);
        let build = |width| {
            let source = SourceIdentity::from_digest(width * stride, [7; 32]);
            let mut lattice = BoundedTokenLatticeBuilder::new(&language, source, caps())
                .expect("lattice");
            for destination in 1..=width {
                lattice.push(TokenEdge::new(TerminalId(0), 0, destination * stride))
                    .expect("canonical fan-out edge");
            }
            lattice.finish()
        };
        let small = recognize_lattice(&language, build(width), FUEL);
        let wide_lattice = build(4 * width);
        let fuel = NonZeroU32::new(batch).expect("nonzero batch");
        let wide = recognize_lattice(&language, wide_lattice.clone(), fuel);
        prop_assert_eq!(&wide, &recognize_lattice(&language, wide_lattice, FUEL));
        // The child contributes one state per destination, and completing it
        // admits the matching start-production state in that column.
        let retained = 2 * (4 * width + 1);
        prop_assert_eq!(wide.forest_nodes(), retained);
        prop_assert_eq!(wide.packed_edges(), retained);
        prop_assert!(wide.transitions() <= 5 * small.transitions());
        let events = normalized_events(wide, &[0, 4 * width * stride], fuel);
        prop_assert_eq!(events.len(), 5);
        prop_assert!(matches!(events[2], ForestEvent::Terminal {
            terminal: TerminalId(0), start: 0, end: 1, ..
        }), "only the edge to EOF contributes to the accepted derivation");
    }

    #[test]
    fn expanding_token_spans_preserves_normalized_events_and_work(
        gaps in proptest::collection::vec(1..=4_096_usize, 1..=12),
        batch in 2..=61_u32,
    ) {
        let language = language();
        let compact: Vec<_> = (0..=gaps.len()).collect();
        let sparse: Vec<_> = std::iter::once(0)
            .chain(gaps.into_iter().scan(0, |offset, length| {
                *offset += length;
                Some(*offset)
            }))
            .collect();
        let wide_fuel = NonZeroU32::new(batch).expect("positive fuel");
        let compact_result = recognize_offsets(&language, &compact, NonZeroU32::MIN);
        let sparse_result = recognize_offsets(&language, &sparse, wide_fuel);
        prop_assert_eq!(compact_result.transitions(), sparse_result.transitions());
        prop_assert_eq!(compact_result.forest_nodes(), sparse_result.forest_nodes());
        prop_assert_eq!(compact_result.packed_edges(), sparse_result.packed_edges());
        prop_assert_eq!(
            normalized_events(compact_result, &compact, NonZeroU32::MIN),
            normalized_events(sparse_result, &sparse, wide_fuel),
        );
    }

    #[test]
    fn completion_preserves_each_chain_link_across_fuel_partitions(
        depth in 1..=48_u32,
        batch in 2..=61_u32,
    ) {
        let language = completion_language(depth);
        let one = recognize(&language, 1, NonZeroU32::MIN);
        let many = recognize(&language, 1, NonZeroU32::new(batch).expect("positive fuel"));
        let states = 2 * (depth as usize + 1);
        prop_assert_eq!(one.forest_nodes(), states);
        prop_assert_eq!(one.packed_edges(), states);
        prop_assert_eq!(one, many);
    }
}

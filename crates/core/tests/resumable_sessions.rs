#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedTokenLattice, BoundedTokenLatticeBuilder, ForestTraversalSession, NonterminalId,
    ParseCapProfile, PreparationFailure, PrepareSession, PreparedGrammar, PreparedTerminal,
    PreparedTextLanguage, RawProduction, RawSymbol, ResumeOutcome, SourceIdentity, TerminalId,
    TerminalKey, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use std::num::NonZeroU32;
use std::sync::Arc;

const fn fuel(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("test fuel is non-zero")
}

fn grammar(order: bool) -> PreparedGrammar<Tok> {
    let terminals = if order {
        vec![
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"a"[..]))),
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"b"[..]))),
        ]
    } else {
        vec![
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"b"[..]))),
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"a"[..]))),
        ]
    };
    PreparedGrammar::new(
        NonterminalId(0),
        terminals.into_boxed_slice(),
        vec![
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            },
            RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(1))].into_boxed_slice(),
            },
        ]
        .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    )
}

fn prepare(order: bool) -> PreparedTextLanguage<Tok> {
    let caps = ParseCapProfile::default();
    let raw = grammar(order);
    let mut session = PrepareSession::new(raw, caps);
    loop {
        match session.resume(fuel(3)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn lattice(language: &PreparedTextLanguage<Tok>, terminal: TerminalId) -> BoundedTokenLattice<Tok> {
    let source = SourceIdentity::from_digest(1, [7; 32]);
    let mut builder = BoundedTokenLatticeBuilder::new(language, source, ParseCapProfile::default())
        .expect("builder");
    builder.push(TokenEdge::new(terminal, 0, 1)).expect("edge");
    builder.finish()
}

fn recognition(
    language: &PreparedTextLanguage<Tok>,
    step: u32,
) -> TerminalOutcome<
    earley_parsing_core::parser::resumable::Recognition<Tok>,
    earley_parsing_core::parser::resumable::ResourceFailure,
> {
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(lattice(language, TerminalId(0)))
        .caps(ParseCapProfile::default())
        .build()
        .expect("parse session");
    loop {
        match session.resume(fuel(step)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return session.into_terminal().expect("terminal session");
            }
        }
    }
}

#[test]
fn preparation_has_terminal_extraction_and_cancellation_laws() {
    let language = prepare(true);
    assert_eq!(language.language_id().0.len(), 32);

    let caps = ParseCapProfile::default();
    let raw = grammar(true);
    let mut cancelled = PrepareSession::new(raw, caps);
    cancelled.cancel();
    cancelled.cancel();
    assert!(matches!(
        cancelled.resume(fuel(1)),
        ResumeOutcome::Cancelled
    ));
    assert!(matches!(
        cancelled.into_terminal(),
        Ok(TerminalOutcome::Cancelled)
    ));
}

#[test]
fn exact_total_transition_cap_is_typed_and_terminal() {
    let caps = ParseCapProfile::builder().total_transitions(1).build();
    let raw = grammar(true);
    let mut session = PrepareSession::new(raw, caps);
    let mut failed = false;
    while let ResumeOutcome::Yielded { .. } = session.resume(fuel(1)) {}
    if let ResumeOutcome::Failed(error) = session.resume(fuel(1)) {
        failed = matches!(
            error,
            PreparationFailure::Resource(error)
                if error.limit == 1 && error.consumed == 1 && error.requested == 1
        );
    }
    assert!(failed, "the exact cap must fail with complete operands");
}

#[test]
fn language_identity_rejects_reversed_terminal_order() {
    let first = prepare(true);
    let second = prepare(false);
    assert_ne!(first.language_id(), second.language_id());
    let result = TextParseSession::builder()
        .language(first)
        .lattice(lattice(&second, TerminalId(0)))
        .caps(ParseCapProfile::default())
        .build();
    let error = result.expect_err("different prepared languages must not mix");
    assert!(matches!(
        error,
        earley_parsing_core::parser::resumable::SessionConstructionError::LanguageMismatch { .. }
    ));
}

#[test]
fn source_position_lattice_keeps_overlapping_alternatives() {
    let language = prepare(true);
    let source = SourceIdentity::from_digest(1, [8; 32]);
    let mut builder =
        BoundedTokenLatticeBuilder::new(&language, source, ParseCapProfile::default())
            .expect("builder");
    builder
        .push(TokenEdge::new(TerminalId(0), 0, 1))
        .expect("A edge");
    builder
        .push(TokenEdge::new(TerminalId(1), 0, 1))
        .expect("B edge");
    let lattice = builder.finish();
    let mut session = TextParseSession::builder()
        .language(Arc::new(language))
        .lattice(lattice)
        .caps(ParseCapProfile::default())
        .build()
        .expect("parse session");
    loop {
        match session.resume(fuel(3)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(result) => assert!(result.accepted()),
            ResumeOutcome::Failed(error) => panic!("recognition failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("recognition cancelled"),
        }
        if let ResumeOutcome::Completed(_) = session.resume(fuel(1)) {
            break;
        }
    }
}

#[test]
fn fuel_partition_does_not_change_terminal_recognition() {
    let language = prepare(true);
    let one = recognition(&language, 1);
    let many = recognition(&language, 7);
    assert_eq!(one, many);
}

#[test]
fn linked_columns_and_queues_survive_wide_growth_under_one_fuel() {
    let raw = PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]
        .into_boxed_slice(),
        (0..24)
            .map(|_| RawProduction {
                lhs: NonterminalId(0),
                rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    );
    let mut preparation = PrepareSession::new(raw, ParseCapProfile::default());
    let language = loop {
        match preparation.resume(fuel(3)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(value) => break value.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    };
    let caps = ParseCapProfile::builder()
        .chart_items(128)
        .packed_edges(128)
        .build();
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(lattice(&language, TerminalId(0)))
        .caps(caps)
        .build()
        .expect("parse session");
    let mut slices = 0;
    loop {
        match session.resume(fuel(1)) {
            ResumeOutcome::Yielded { .. } => slices += 1,
            ResumeOutcome::Completed(result) => {
                assert!(result.accepted());
                assert!(slices > 24);
                break;
            }
            ResumeOutcome::Failed(error) => panic!("recognition failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("recognition cancelled"),
        }
    }
}

#[test]
fn cyclic_grammar_is_iterative_and_cancellable() {
    let language = {
        let raw = PreparedGrammar::new(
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
        );
        let mut session = PrepareSession::new(raw, ParseCapProfile::default());
        loop {
            match session.resume(fuel(3)) {
                ResumeOutcome::Yielded { .. } => {}
                ResumeOutcome::Completed(value) => break value.clone(),
                ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
                ResumeOutcome::Cancelled => panic!("cancelled"),
            }
        }
    };
    let mut session = TextParseSession::builder()
        .language(Arc::new(language.clone()))
        .lattice(lattice(&language, TerminalId(0)))
        .caps(ParseCapProfile::default())
        .build()
        .expect("parse session");
    for _ in 0..8 {
        assert!(matches!(
            session.resume(fuel(1)),
            ResumeOutcome::Yielded { .. }
        ));
    }
    session.cancel();
    assert!(matches!(session.resume(fuel(1)), ResumeOutcome::Cancelled));
}

#[test]
fn bounded_forest_traversal_is_resumable() {
    let language = prepare(true);
    let parsed = recognition(&language, 2);
    let recognition = match parsed {
        TerminalOutcome::Completed(value) => value,
        other => panic!("expected recognition: {other:?}"),
    };
    assert!(recognition.accepted());
    let mut traversal =
        ForestTraversalSession::new(recognition, ParseCapProfile::default()).expect("traversal");
    loop {
        match traversal.resume(fuel(1)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(tree) => {
                assert_eq!(tree.tokens().len(), 1);
                assert!(tree.forest_nodes() > 0);
                assert!(tree.packed_edges() > 0);
                assert_ne!(tree.events(), []);
                break;
            }
            ResumeOutcome::Failed(error) => panic!("traversal failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("traversal cancelled"),
        }
    }
}

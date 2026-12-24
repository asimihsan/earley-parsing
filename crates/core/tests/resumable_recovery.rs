#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedTokenLatticeBuilder, ForestEvent, ForestTraversalSession, NonterminalId,
    ParseCapProfile, PrepareSession, PreparedGrammar, PreparedTerminal, RawProduction, RawSymbol,
    RecognitionDisposition, RecognitionStrategy, RecoveryEdit, ResourceKind, ResumeOutcome,
    SourceIdentity, TerminalId, TerminalKey, TerminalOutcome, TerminalRole, TextParseSession,
    TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use std::num::NonZeroU32;
use std::sync::Arc;

const fn fuel(value: u32) -> NonZeroU32 {
    // Test constants are non-zero by construction.
    NonZeroU32::new(value).expect("fuel")
}

fn language() -> earley_parsing_core::parser::resumable::PreparedTextLanguage<Tok> {
    language_with_role(TerminalRole::Recovery(RecoveryEdit::InsertMissing))
}

fn language_with_role(
    role: TerminalRole,
) -> earley_parsing_core::parser::resumable::PreparedTextLanguage<Tok> {
    let raw = PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::new(
            TerminalKey::new(Box::from(&b"missing-semicolon"[..])),
            role,
        )]
        .into_boxed_slice(),
        vec![RawProduction {
            lhs: NonterminalId(0),
            rhs: vec![RawSymbol::Terminal(TerminalId(0))].into_boxed_slice(),
        }]
        .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    );
    assert_eq!(raw.terminals[0].role, role);
    prepare(raw)
}

fn prepare(
    raw: PreparedGrammar<Tok>,
) -> earley_parsing_core::parser::resumable::PreparedTextLanguage<Tok> {
    let mut preparation = PrepareSession::new(raw, ParseCapProfile::default());
    loop {
        match preparation.resume(fuel(7)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn sparse_eof_language() -> earley_parsing_core::parser::resumable::PreparedTextLanguage<Tok> {
    let terminal = |id| RawSymbol::Terminal(TerminalId(id));
    let production = |last| RawProduction {
        lhs: NonterminalId(0),
        rhs: Box::new([terminal(0), terminal(last)]),
    };
    prepare(PreparedGrammar::new(
        NonterminalId(0),
        Box::new([
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"value"[..]))),
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b";"[..]))),
            PreparedTerminal::new(
                TerminalKey::new(Box::from(&b"missing-semicolon"[..])),
                TerminalRole::Recovery(RecoveryEdit::InsertMissing),
            ),
        ]),
        Box::new([production(1), production(2)]),
        Box::new([]),
        Box::new([]),
    ))
}

#[test]
fn sparse_eof_recovery_preserves_spans_and_cumulative_fuel() {
    let language = Arc::new(sparse_eof_language());
    let end = 1 << 18;
    let parse = |tail: Option<TerminalId>, caps: ParseCapProfile| {
        let mut lattice = BoundedTokenLatticeBuilder::new(
            &language,
            SourceIdentity::from_digest(end, [0; 32]),
            caps.clone(),
        )
        .expect("source");
        let value_end = if tail == Some(TerminalId(2)) {
            end
        } else {
            end - 1
        };
        lattice
            .push(TokenEdge::new(TerminalId(0), 0, value_end))
            .expect("value");
        if let Some(tail) = tail {
            lattice
                .push(TokenEdge::new(tail, value_end, end))
                .expect("terminator");
        }
        finish(
            TextParseSession::builder()
                .language(Arc::clone(&language))
                .lattice(lattice.finish())
                .caps(caps)
                .strategy(RecognitionStrategy::StrictThenRecovery)
                .build()
                .expect("session"),
        )
    };
    let generous = ParseCapProfile::builder()
        .source_bytes(end)
        .positions(end + 1)
        .build();
    let disposition = |tail| match parse(tail, generous.clone()) {
        TerminalOutcome::Completed(result) => result.into_disposition(),
        other => panic!("pass must complete: {other:?}"),
    };
    assert_eq!(
        disposition(Some(TerminalId(1))),
        RecognitionDisposition::AcceptedStrict
    );
    let RecognitionDisposition::RejectedAfterRecovery {
        strict_rejection,
        recovery_rejection,
    } = disposition(None)
    else {
        panic!("both passes must reject");
    };
    assert_eq!(strict_rejection.position, end);
    assert_eq!(recovery_rejection.position, end);
    let TerminalOutcome::Completed(result) = parse(Some(TerminalId(2)), generous) else {
        panic!("recovery must complete");
    };
    let transitions = result.transitions();
    assert!(matches!(
        result.clone().into_disposition(),
        RecognitionDisposition::AcceptedAfterRecovery { .. }
    ));
    let mut traversal =
        ForestTraversalSession::new(result, ParseCapProfile::default()).expect("traversal");
    while let ResumeOutcome::Yielded { .. } = traversal.resume(fuel(9)) {}
    let TerminalOutcome::Completed(cst) = traversal.into_terminal().expect("terminal traversal")
    else {
        panic!("recovery traversal must complete");
    };
    assert!(cst.events().contains(&ForestEvent::Terminal {
        terminal: TerminalId(2),
        role: TerminalRole::Recovery(RecoveryEdit::InsertMissing),
        start: end,
        end,
    }));
    let bounded = |limit| {
        ParseCapProfile::builder()
            .source_bytes(end)
            .positions(end + 1)
            .total_transitions(limit)
            .build()
    };
    assert!(matches!(
        parse(Some(TerminalId(2)), bounded(transitions)),
        TerminalOutcome::Completed(result) if result.accepted()
    ));
    assert!(matches!(
        parse(Some(TerminalId(2)), bounded(transitions - 1)),
        TerminalOutcome::Failed(error)
            if error.resource == ResourceKind::Transitions && error.limit == transitions - 1
    ));
}

fn lattice(
    language: &earley_parsing_core::parser::resumable::PreparedTextLanguage<Tok>,
) -> earley_parsing_core::parser::resumable::BoundedTokenLattice<Tok> {
    let mut builder = BoundedTokenLatticeBuilder::new(
        language,
        SourceIdentity::from_digest(0, [8; 32]),
        ParseCapProfile::default(),
    )
    .expect("lattice builder");
    builder
        .push(TokenEdge::new(TerminalId(0), 0, 0))
        .expect("recovery epsilon edge");
    builder.finish()
}

fn empty_lattice(
    language: &earley_parsing_core::parser::resumable::PreparedTextLanguage<Tok>,
) -> earley_parsing_core::parser::resumable::BoundedTokenLattice<Tok> {
    BoundedTokenLatticeBuilder::new(
        language,
        SourceIdentity::from_digest(0, [6; 32]),
        ParseCapProfile::default(),
    )
    .expect("lattice builder")
    .finish()
}

fn finish(
    mut session: TextParseSession<Tok>,
) -> TerminalOutcome<
    earley_parsing_core::parser::resumable::Recognition<Tok>,
    earley_parsing_core::parser::resumable::ResourceFailure,
> {
    loop {
        match session.resume(fuel(3)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return session.into_terminal().expect("terminal");
            }
        }
    }
}

#[test]
fn default_strict_ignores_recovery_edges_but_recovery_admits_them() {
    let language = Arc::new(language());
    let strict = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .build()
        .expect("strict session");
    let strict = match finish(strict) {
        TerminalOutcome::Completed(value) => value,
        other => panic!("strict did not complete: {other:?}"),
    };
    assert!(!strict.accepted());
    assert_eq!(strict.strategy(), RecognitionStrategy::Strict);
    assert!(matches!(
        strict.into_disposition(),
        earley_parsing_core::parser::resumable::RecognitionDisposition::RejectedStrict { .. }
    ));

    let recovery = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::Recovery)
        .build()
        .expect("recovery session");
    let recovery = match finish(recovery) {
        TerminalOutcome::Completed(value) => value,
        other => panic!("recovery did not complete: {other:?}"),
    };
    assert!(recovery.accepted());
    assert_eq!(recovery.strategy(), RecognitionStrategy::Recovery);

    let combined = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("strict-then-recovery session");
    let combined = match finish(combined) {
        TerminalOutcome::Completed(value) => value,
        other => panic!("combined did not complete: {other:?}"),
    };
    assert!(combined.accepted());
    match combined.into_disposition() {
        earley_parsing_core::parser::resumable::RecognitionDisposition::AcceptedAfterRecovery {
            strict_rejection,
        } => {
            assert_eq!(strict_rejection.position, 0);
        }
        other => panic!("recovery should accept the repair edge: {other:?}"),
    }
}

#[test]
fn normal_terminals_reject_epsilon_edges() {
    let raw: PreparedGrammar<Tok> = PreparedGrammar::new(
        NonterminalId(0),
        vec![PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"normal"[..],
        )))]
        .into_boxed_slice(),
        Box::new([]),
        Box::new([]),
        Box::new([]),
    );
    let mut preparation = PrepareSession::new(raw, ParseCapProfile::default());
    let language = loop {
        match preparation.resume(fuel(7)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => break language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    };
    let mut builder = BoundedTokenLatticeBuilder::new(
        &language,
        SourceIdentity::from_digest(1, [9; 32]),
        ParseCapProfile::default(),
    )
    .expect("builder");
    assert!(matches!(
        builder.push(TokenEdge::new(TerminalId(0), 0, 0)),
        Err(earley_parsing_core::parser::resumable::LatticeInputError::InvalidSpan { .. })
    ));
}

#[test]
fn recovery_edit_roles_enforce_span_shapes() {
    let replacing = Arc::new(language_with_role(TerminalRole::Recovery(
        RecoveryEdit::ReplaceInvalid,
    )));
    let mut replacing_builder = BoundedTokenLatticeBuilder::new(
        &replacing,
        SourceIdentity::from_digest(1, [1; 32]),
        ParseCapProfile::default(),
    )
    .expect("builder");
    assert!(matches!(
        replacing_builder.push(TokenEdge::new(TerminalId(0), 0, 0)),
        Err(
            earley_parsing_core::parser::resumable::LatticeInputError::EpsilonRequiresRecovery { .. }
        )
    ));

    let inserting = Arc::new(language());
    let mut inserting_builder = BoundedTokenLatticeBuilder::new(
        &inserting,
        SourceIdentity::from_digest(1, [2; 32]),
        ParseCapProfile::default(),
    )
    .expect("builder");
    assert!(matches!(
        inserting_builder.push(TokenEdge::new(TerminalId(0), 0, 1)),
        Err(earley_parsing_core::parser::resumable::LatticeInputError::InvalidSpan { .. })
    ));
}

#[test]
fn strict_then_recovery_reports_both_rejection_passes() {
    let language = Arc::new(language());
    let session = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(empty_lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("session");
    let result = match finish(session) {
        TerminalOutcome::Completed(value) => value,
        other => panic!("rejection did not complete: {other:?}"),
    };
    assert!(!result.accepted());
    match result.into_disposition() {
        earley_parsing_core::parser::resumable::RecognitionDisposition::RejectedAfterRecovery {
            strict_rejection,
            recovery_rejection,
        } => {
            assert_eq!(strict_rejection.position, 0);
            assert_eq!(recovery_rejection.position, 0);
        }
        other => panic!("unexpected disposition: {other:?}"),
    }
}

#[test]
fn strict_then_recovery_is_fuel_partition_invariant() {
    let language = Arc::new(language());
    let one = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("session");
    let many = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("session");
    let one = finish(one);
    let mut many = many;
    let many = loop {
        match many.resume(fuel(17)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                break many.into_terminal().expect("terminal");
            }
        }
    };
    assert_eq!(one, many);
}

#[test]
fn cancellation_during_strict_then_recovery_is_idempotent() {
    let language = Arc::new(language());
    let mut session = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("session");
    for _ in 0..32 {
        if !matches!(session.resume(fuel(1)), ResumeOutcome::Yielded { .. }) {
            break;
        }
    }
    session.cancel();
    session.cancel();
    assert!(matches!(
        session.resume(fuel(1)),
        ResumeOutcome::Cancelled | ResumeOutcome::Completed(_)
    ));
}

#[test]
fn strict_and_recovery_share_transition_and_forest_caps() {
    let language = Arc::new(language());
    let baseline = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(ParseCapProfile::default())
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("baseline session");
    let baseline = match finish(baseline) {
        TerminalOutcome::Completed(value) => value,
        other => panic!("baseline did not complete: {other:?}"),
    };
    let transitions = baseline.transitions();
    let nodes = baseline.forest_nodes();
    let edges = baseline.packed_edges();

    let exact = ParseCapProfile::builder()
        .total_transitions(transitions)
        .chart_items(nodes)
        .sppf_nodes(nodes)
        .packed_edges(edges)
        .build();
    let exact_session = TextParseSession::builder()
        .language(Arc::clone(&language))
        .lattice(lattice(&language))
        .caps(exact)
        .strategy(RecognitionStrategy::StrictThenRecovery)
        .build()
        .expect("exact session");
    assert!(matches!(
        finish(exact_session),
        TerminalOutcome::Completed(value) if value.accepted()
    ));

    let failures = [
        (
            ResourceKind::Transitions,
            ParseCapProfile::builder()
                .total_transitions(transitions - 1)
                .build(),
        ),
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
    ];
    for (resource, caps) in failures {
        let session = TextParseSession::builder()
            .language(Arc::clone(&language))
            .lattice(lattice(&language))
            .caps(caps)
            .strategy(RecognitionStrategy::StrictThenRecovery)
            .build()
            .expect("bounded session");
        assert!(matches!(
            finish(session),
            TerminalOutcome::Failed(error) if error.resource == resource
        ));
    }
}

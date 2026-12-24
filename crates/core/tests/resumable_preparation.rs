#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedTokenLattice, BoundedTokenLatticeBuilder, LatticeInputError, NonterminalId,
    ParseCapProfile, PreparationFailure, PreparationInputError, PrepareSession, PreparedGrammar,
    PreparedTerminal, PreparedTextLanguage, RawCohort, RawProduction, RawSymbol, ResourceKind,
    ResumeOutcome, SourceIdentity, TerminalId, TerminalKey, TerminalReferenceContext, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use proptest::prelude::*;
use std::num::NonZeroU32;

const fn fuel(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("test fuel is non-zero")
}

fn raw(policy: &[u8]) -> PreparedGrammar<Tok> {
    raw_with_cohorts(policy, Box::new([]))
}

fn raw_with_cohorts(policy: &[u8], cohorts: Box<[RawCohort]>) -> PreparedGrammar<Tok> {
    PreparedGrammar::new(
        NonterminalId(0),
        vec![
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"a"[..]))),
            PreparedTerminal::normal(TerminalKey::new(Box::from(&b"b"[..]))),
        ]
        .into_boxed_slice(),
        vec![RawProduction {
            lhs: NonterminalId(0),
            rhs: vec![
                RawSymbol::Terminal(TerminalId(0)),
                RawSymbol::Terminal(TerminalId(1)),
            ]
            .into_boxed_slice(),
        }]
        .into_boxed_slice(),
        cohorts,
        Box::from(policy),
    )
}

fn terminal_preparation(
    mut session: PrepareSession<Tok>,
) -> Result<PreparedTextLanguage<Tok>, PreparationFailure> {
    loop {
        match session.resume(fuel(5)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return Ok(language.clone()),
            ResumeOutcome::Failed(error) => return Err(error.clone()),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn prepare(policy: &[u8], step: u32) -> PreparedTextLanguage<Tok> {
    let mut session = PrepareSession::new(raw(policy), ParseCapProfile::default());
    loop {
        match session.resume(fuel(step)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => return language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

#[test]
fn prepared_language_id_matches_the_version_four_fixture() {
    assert_eq!(
        prepare(b"policy-one", 1).language_id().0,
        [
            0x44, 0x1f, 0xe4, 0xe0, 0xab, 0xf9, 0xde, 0xa8, 0x0e, 0xe5, 0xf6, 0xf5, 0x7d, 0xe7,
            0x10, 0xe3, 0xcf, 0x43, 0x38, 0x71, 0x9f, 0x36, 0xdf, 0x71, 0x92, 0xa4, 0xa5, 0xab,
            0x15, 0x73, 0xbb, 0x77,
        ]
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn prepared_language_id_is_independent_of_resume_slice(
        policy in proptest::collection::vec(any::<u8>(), 0..33),
        fuel in 2..=37_u32,
    ) {
        prop_assert_eq!(
            prepare(&policy, 1).language_id(),
            prepare(&policy, fuel).language_id(),
        );
    }
}

#[test]
fn preparation_hashes_policy_and_grammar_incrementally() {
    let one = prepare(b"policy-one", 1);
    let many = prepare(b"policy-one", 17);
    let changed = prepare(b"policy-two", 17);
    assert_eq!(one.language_id(), many.language_id());
    assert_ne!(one.language_id(), changed.language_id());
    assert_eq!(one.terminal_count(), 2);
    assert!(one.terminal_role(TerminalId(0)).is_some());
    assert_eq!(one.terminal_role(TerminalId(2)), None);
}

#[test]
fn cohorts_are_validated_capped_and_part_of_language_identity() {
    let first_raw = raw_with_cohorts(
        b"policy",
        vec![RawCohort {
            members: vec![TerminalId(0), TerminalId(1)].into_boxed_slice(),
        }]
        .into_boxed_slice(),
    );
    let changed = raw_with_cohorts(
        b"policy",
        vec![RawCohort {
            members: vec![TerminalId(1)].into_boxed_slice(),
        }]
        .into_boxed_slice(),
    );
    let first = terminal_preparation(PrepareSession::new(
        first_raw.clone(),
        ParseCapProfile::default(),
    ))
    .expect("first cohort language");
    let changed = terminal_preparation(PrepareSession::new(changed, ParseCapProfile::default()))
        .expect("changed cohort language");
    assert_ne!(first.language_id(), changed.language_id());
    assert_eq!(first.cohorts(), first_raw.cohorts.as_ref());

    let cohort_error = terminal_preparation(PrepareSession::new(
        first_raw.clone(),
        ParseCapProfile::builder().cohorts(0).build(),
    ))
    .expect_err("cohort count must be capped");
    let PreparationFailure::Resource(cohort_error) = cohort_error else {
        panic!("cohort count should be a resource failure")
    };
    assert_eq!(cohort_error.resource, ResourceKind::Cohorts);
    assert_eq!((cohort_error.consumed, cohort_error.requested), (0, 1));

    let member_error = terminal_preparation(PrepareSession::new(
        first_raw,
        ParseCapProfile::builder().total_cohort_members(1).build(),
    ))
    .expect_err("cohort members must be capped");
    let PreparationFailure::Resource(member_error) = member_error else {
        panic!("cohort members should be a resource failure")
    };
    assert_eq!(member_error.resource, ResourceKind::CohortMembers);
    assert_eq!((member_error.consumed, member_error.requested), (0, 2));
}

#[test]
fn malformed_preparation_input_is_not_reported_as_resource_exhaustion() {
    let mut empty = raw(b"policy");
    empty.terminals[0] = PreparedTerminal::normal(TerminalKey::new(Box::new([])));
    assert!(matches!(
        terminal_preparation(PrepareSession::new(empty, ParseCapProfile::default())),
        Err(PreparationFailure::InvalidInput(
            PreparationInputError::EmptyTerminalKey { terminal: 0 }
        ))
    ));

    let mut duplicate = raw(b"policy");
    duplicate.terminals[1] = PreparedTerminal::normal(TerminalKey::new(Box::from(&b"a"[..])));
    assert!(matches!(
        terminal_preparation(PrepareSession::new(duplicate, ParseCapProfile::default())),
        Err(PreparationFailure::InvalidInput(
            PreparationInputError::DuplicateTerminalKey {
                first: 0,
                duplicate: 1
            }
        ))
    ));

    let mut unknown = raw(b"policy");
    unknown.productions[0].rhs[1] = RawSymbol::Terminal(TerminalId(2));
    assert!(matches!(
        terminal_preparation(PrepareSession::new(unknown, ParseCapProfile::default())),
        Err(PreparationFailure::InvalidInput(
            PreparationInputError::UnknownTerminal {
                terminal: TerminalId(2),
                terminal_count: 2,
                context: TerminalReferenceContext::ProductionSymbol {
                    production: 0,
                    symbol: 1
                }
            }
        ))
    ));

    let noncanonical = raw_with_cohorts(
        b"policy",
        vec![RawCohort {
            members: vec![TerminalId(1), TerminalId(0)].into_boxed_slice(),
        }]
        .into_boxed_slice(),
    );
    assert!(matches!(
        terminal_preparation(PrepareSession::new(
            noncanonical,
            ParseCapProfile::default()
        )),
        Err(PreparationFailure::InvalidInput(
            PreparationInputError::NonCanonicalCohortMembers {
                cohort: 0,
                previous: TerminalId(1),
                next: TerminalId(0)
            }
        ))
    ));
}

#[test]
fn builder_accepts_exact_source_identity_and_canonical_edges() {
    let language = prepare(b"policy", 7);
    let source = SourceIdentity::from_digest(2, [9; 32]);
    let mut builder =
        BoundedTokenLattice::<Tok>::builder(&language, source, ParseCapProfile::default())
            .expect("builder");
    builder
        .push(TokenEdge::new(TerminalId(0), 0, 1))
        .expect("first edge");
    builder
        .push(TokenEdge::new(TerminalId(1), 1, 2))
        .expect("second edge");
    assert_eq!(builder.finish().source_digest(), [9; 32]);
}

#[test]
fn builder_rejects_noncanonical_unknown_and_invalid_edges() {
    let language = prepare(b"policy", 7);
    let source = SourceIdentity::from_digest(1, [3; 32]);
    let mut builder =
        BoundedTokenLatticeBuilder::<Tok>::new(&language, source, ParseCapProfile::default())
            .expect("builder");
    builder
        .push(TokenEdge::new(TerminalId(0), 0, 1))
        .expect("edge");
    assert!(matches!(
        builder.push(TokenEdge::new(TerminalId(0), 0, 1)),
        Err(LatticeInputError::NonCanonicalOrder { .. })
    ));
    assert!(matches!(
        builder.push(TokenEdge::new(TerminalId(99), 0, 1)),
        Err(LatticeInputError::UnknownTerminal { .. })
    ));
    assert!(matches!(
        builder.push(TokenEdge::new(TerminalId(0), 1, 1)),
        Err(LatticeInputError::InvalidSpan { .. })
    ));
}

#[test]
fn cancellation_retains_work_and_is_idempotent() {
    let mut session = PrepareSession::new(raw(b"policy"), ParseCapProfile::default());
    assert!(matches!(
        session.resume(fuel(1)),
        ResumeOutcome::Yielded { .. }
    ));
    session.cancel();
    session.cancel();
    assert!(matches!(session.resume(fuel(1)), ResumeOutcome::Cancelled));
    assert!(matches!(
        session.into_terminal(),
        Ok(earley_parsing_core::parser::resumable::TerminalOutcome::Cancelled)
    ));
}

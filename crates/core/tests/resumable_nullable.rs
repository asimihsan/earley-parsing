#![allow(missing_docs, clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedTokenLatticeBuilder, NonterminalId, ParseCapProfile, PrepareSession, PreparedGrammar,
    PreparedTextLanguage, RawProduction, RawSymbol, ResumeOutcome, SourceIdentity, TerminalOutcome,
    TextParseSession,
};
use earley_parsing_core::test_util::Tok;
use std::num::NonZeroU32;
use std::sync::Arc;

const fn fuel(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("non-zero fuel")
}

fn prepare(productions: Vec<RawProduction>) -> PreparedTextLanguage<Tok> {
    let raw = PreparedGrammar::new(
        NonterminalId(0),
        Box::new([]),
        productions.into_boxed_slice(),
        Box::new([]),
        Box::new([]),
    );
    let mut session = PrepareSession::new(raw, ParseCapProfile::default());
    loop {
        match session.resume(fuel(7)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(language) => break language.clone(),
            ResumeOutcome::Failed(error) => panic!("preparation failed: {error:?}"),
            ResumeOutcome::Cancelled => panic!("preparation cancelled"),
        }
    }
}

fn empty_lattice(
    language: &PreparedTextLanguage<Tok>,
) -> earley_parsing_core::parser::resumable::BoundedTokenLattice<Tok> {
    BoundedTokenLatticeBuilder::new(
        language,
        SourceIdentity::from_digest(0, [3; 32]),
        ParseCapProfile::default(),
    )
    .expect("lattice")
    .finish()
}

fn finish(
    mut session: TextParseSession<Tok>,
    step: u32,
) -> TerminalOutcome<
    earley_parsing_core::parser::resumable::Recognition<Tok>,
    earley_parsing_core::parser::resumable::ResourceFailure,
> {
    loop {
        match session.resume(fuel(step)) {
            ResumeOutcome::Yielded { .. } => {}
            ResumeOutcome::Completed(_) | ResumeOutcome::Failed(_) | ResumeOutcome::Cancelled => {
                return session.into_terminal().expect("terminal");
            }
        }
    }
}

fn production(lhs: u32, rhs: Vec<RawSymbol>) -> RawProduction {
    RawProduction {
        lhs: NonterminalId(lhs),
        rhs: rhs.into_boxed_slice(),
    }
}

#[test]
fn repeated_nullable_waiter_after_completion_is_accepted() {
    let language = Arc::new(prepare(vec![
        production(
            0,
            vec![
                RawSymbol::Nonterminal(NonterminalId(1)),
                RawSymbol::Nonterminal(NonterminalId(1)),
            ],
        ),
        production(1, vec![]),
    ]));
    let result = finish(
        TextParseSession::builder()
            .language(Arc::clone(&language))
            .lattice(empty_lattice(&language))
            .caps(ParseCapProfile::default())
            .build()
            .expect("session"),
        1,
    );
    assert!(matches!(result, TerminalOutcome::Completed(value) if value.accepted()));
}

#[test]
fn nullable_chain_and_cycle_remain_bounded() {
    for productions in [
        vec![
            production(0, vec![RawSymbol::Nonterminal(NonterminalId(1))]),
            production(1, vec![RawSymbol::Nonterminal(NonterminalId(2))]),
            production(2, vec![]),
        ],
        vec![
            production(0, vec![RawSymbol::Nonterminal(NonterminalId(1))]),
            production(1, vec![RawSymbol::Nonterminal(NonterminalId(1))]),
            production(1, vec![]),
        ],
    ] {
        let language = Arc::new(prepare(productions));
        let result = finish(
            TextParseSession::builder()
                .language(Arc::clone(&language))
                .lattice(empty_lattice(&language))
                .caps(ParseCapProfile::default())
                .build()
                .expect("session"),
            1,
        );
        assert!(matches!(result, TerminalOutcome::Completed(value) if value.accepted()));
    }
}

#[test]
fn nullable_fuel_partition_is_invariant() {
    let language = Arc::new(prepare(vec![
        production(
            0,
            vec![
                RawSymbol::Nonterminal(NonterminalId(1)),
                RawSymbol::Nonterminal(NonterminalId(1)),
            ],
        ),
        production(1, vec![]),
    ]));
    let one = finish(
        TextParseSession::builder()
            .language(Arc::clone(&language))
            .lattice(empty_lattice(&language))
            .caps(ParseCapProfile::default())
            .build()
            .expect("session"),
        1,
    );
    let many = finish(
        TextParseSession::builder()
            .language(Arc::clone(&language))
            .lattice(empty_lattice(&language))
            .caps(ParseCapProfile::default())
            .build()
            .expect("session"),
        19,
    );
    assert_eq!(one, many);
}

#[test]
fn nullable_index_has_a_typed_chart_cap_boundary() {
    let language = Arc::new(prepare(vec![
        production(0, vec![RawSymbol::Nonterminal(NonterminalId(1))]),
        production(1, vec![]),
    ]));
    let result = finish(
        TextParseSession::builder()
            .language(Arc::clone(&language))
            .lattice(empty_lattice(&language))
            .caps(ParseCapProfile::builder().chart_items(1).build())
            .build()
            .expect("session"),
        1,
    );
    assert!(matches!(
        result,
        TerminalOutcome::Failed(error)
            if error.resource == earley_parsing_core::parser::resumable::ResourceKind::ChartItems
    ));
}

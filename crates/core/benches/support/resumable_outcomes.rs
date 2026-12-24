// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Bounded Criterion cases for ambiguity, recovery, and typed refusal.

use super::resumable_workload::prepare;
use criterion::Criterion;
use earley_parsing_core::parser::resumable::{
    BoundedCst, BoundedTokenLatticeBuilder, ForestEvent, ForestTraversalSession, NonterminalId,
    ParseCapProfile, Phase, PreparedGrammar, PreparedTerminal, PreparedTextLanguage, RawProduction,
    RawSymbol, Recognition, RecognitionDisposition, RecognitionStrategy, RecoveryEdit,
    ResourceFailure, ResourceKind, ResumeOutcome, SourceIdentity, TerminalId, TerminalKey,
    TerminalOutcome, TerminalRole, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use sha2::{Digest, Sha256};
use std::{hint::black_box, num::NonZeroU32, sync::Arc};

const FUEL: NonZeroU32 = NonZeroU32::MIN.saturating_add(1023);
const START: NonterminalId = NonterminalId(0);
const VALUE: TerminalId = TerminalId(0);
const MISSING: TerminalId = TerminalId(2);
const INSERTED: TerminalRole = TerminalRole::Recovery(RecoveryEdit::InsertMissing);

fn terminal(key: &[u8]) -> PreparedTerminal {
    PreparedTerminal::normal(TerminalKey::new(key.into()))
}

fn production<const N: usize>(lhs: u32, rhs: [RawSymbol; N]) -> RawProduction {
    RawProduction {
        lhs: NonterminalId(lhs),
        rhs: Box::new(rhs),
    }
}

fn recognize(
    language: &Arc<PreparedTextLanguage<Tok>>,
    source: SourceIdentity,
    edges: impl IntoIterator<Item = TokenEdge<Tok>>,
    caps: &ParseCapProfile,
    strategy: RecognitionStrategy,
) -> TerminalOutcome<Recognition<Tok>, ResourceFailure> {
    let Ok(mut lattice) = BoundedTokenLatticeBuilder::new(language, source, caps.clone()) else {
        panic!("fixture source exceeds its cap");
    };
    for edge in edges {
        assert!(lattice.push(edge).is_ok());
    }
    let Ok(mut parse) = TextParseSession::builder()
        .language(Arc::clone(language))
        .lattice(lattice.finish())
        .caps(caps.clone())
        .strategy(strategy)
        .build()
    else {
        panic!("could not start fixture recognition");
    };
    while matches!(parse.resume(FUEL), ResumeOutcome::Yielded { .. }) {}
    let Ok(result) = parse.into_terminal() else {
        panic!("finished recognition must have a terminal result");
    };
    result
}

fn traverse(recognized: Recognition<Tok>, caps: &ParseCapProfile) -> BoundedCst<Tok> {
    let Ok(mut session) = ForestTraversalSession::new(recognized, caps.clone()) else {
        panic!("could not start fixture traversal");
    };
    while matches!(session.resume(FUEL), ResumeOutcome::Yielded { .. }) {}
    let Ok(TerminalOutcome::Completed(cst)) = session.into_terminal() else {
        panic!("fixture traversal must succeed");
    };
    cst
}

fn bench_ambiguity(criterion: &mut Criterion) {
    let full = ParseCapProfile::builder().derivation_candidates(2).build();
    let limited = ParseCapProfile::builder().derivation_candidates(1).build();
    let value = RawSymbol::Terminal(VALUE);
    let grammar = PreparedGrammar::new(
        START,
        Box::new([terminal(b"a")]),
        Box::new([
            production(0, [RawSymbol::Nonterminal(NonterminalId(1))]),
            production(0, [RawSymbol::Nonterminal(NonterminalId(2))]),
            production(1, [value]),
            production(2, [value]),
        ]),
        Box::new([]),
        Box::new([]),
    );
    let language = Arc::new(prepare(grammar, full.clone()));
    let source = SourceIdentity::from_digest(1, Sha256::digest(b"a").into());

    let run = |caps: &ParseCapProfile| {
        let TerminalOutcome::Completed(recognized) = recognize(
            &language,
            source,
            [TokenEdge::new(VALUE, 0, 1)],
            caps,
            RecognitionStrategy::Strict,
        ) else {
            panic!("ambiguous fixture recognition must succeed");
        };
        traverse(recognized, caps)
    };
    let exact = run(&full);
    let capped = run(&limited);
    assert!(exact.accepted() && capped.accepted());
    assert_eq!((exact.derivations(), exact.overflowed()), (2, false));
    assert_eq!((capped.derivations(), capped.overflowed()), (1, true));
    assert_eq!(&exact.candidates()[..1], capped.candidates());

    let mut group = criterion.benchmark_group("resumable-ambiguity");
    for (name, caps) in [("exact", &full), ("limited", &limited)] {
        group.bench_function(name, |bencher| bencher.iter(|| black_box(run(caps))));
    }
    group.finish();
}

fn bench_recovery(criterion: &mut Criterion) {
    let grammar = PreparedGrammar::new(
        START,
        Box::new([
            terminal(b"value"),
            terminal(b";"),
            PreparedTerminal::new(
                TerminalKey::new(Box::from(&b"missing-semicolon"[..])),
                INSERTED,
            ),
        ]),
        Box::new([
            production(
                0,
                [
                    RawSymbol::Terminal(VALUE),
                    RawSymbol::Terminal(TerminalId(1)),
                ],
            ),
            production(
                0,
                [RawSymbol::Terminal(VALUE), RawSymbol::Terminal(MISSING)],
            ),
        ]),
        Box::new([]),
        Box::new([]),
    );
    let generous = ParseCapProfile::default();
    let language = Arc::new(prepare(grammar, generous.clone()));
    let value = [b'a'; 768];
    let end = value.len();
    let source = SourceIdentity::from_digest(end, Sha256::digest(value).into());
    let recognize_with = |caps: &ParseCapProfile, strategy| {
        recognize(
            &language,
            source,
            [
                TokenEdge::new(VALUE, 0, end),
                TokenEdge::new(MISSING, end, end),
            ],
            caps,
            strategy,
        )
    };

    let run = |caps| recognize_with(caps, RecognitionStrategy::StrictThenRecovery);

    let TerminalOutcome::Completed(recovered) = run(&generous) else {
        panic!("fixture must recover");
    };
    let exact = recovered.transitions();
    assert!(matches!(
        recovered.clone().into_disposition(),
        RecognitionDisposition::AcceptedAfterRecovery { .. },
    ));
    let cst = traverse(recovered, &generous);
    assert!(cst.events().contains(&ForestEvent::Terminal {
        terminal: MISSING,
        role: INSERTED,
        start: end,
        end,
    }));

    let caps = |limit| ParseCapProfile::builder().total_transitions(limit).build();
    let enough = caps(exact);
    let short = exact - 1;
    let too_few = caps(short);
    // Each pass fits independently at the one-short combined budget.
    let TerminalOutcome::Completed(strict) = recognize_with(&too_few, RecognitionStrategy::Strict)
    else {
        panic!("strict-only recognition must finish at the shared budget");
    };
    assert!(matches!(
        strict.into_disposition(),
        RecognitionDisposition::RejectedStrict { .. }
    ));
    let TerminalOutcome::Completed(recovery) =
        recognize_with(&too_few, RecognitionStrategy::Recovery)
    else {
        panic!("recovery-only recognition must finish at the shared budget");
    };
    assert_eq!(
        recovery.into_disposition(),
        RecognitionDisposition::AcceptedRecovery
    );
    assert!(matches!(
        run(&enough),
        TerminalOutcome::Completed(result) if result.accepted() && result.transitions() == exact
    ));
    assert!(matches!(
        run(&too_few),
        TerminalOutcome::Failed(error) if error == ResourceFailure {
            phase: Phase::Recognition,
            resource: ResourceKind::Transitions,
            limit: short,
            consumed: short,
            requested: 1,
        }
    ));

    let mut group = criterion.benchmark_group("resumable-recovery");
    for (name, caps) in [("exact", &enough), ("one-short", &too_few)] {
        group.bench_function(name, |bencher| bencher.iter(|| black_box(run(caps))));
    }
    group.finish();
}

pub fn bench_outcomes(criterion: &mut Criterion) {
    bench_ambiguity(criterion);
    bench_recovery(criterion);
}

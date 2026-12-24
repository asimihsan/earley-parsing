// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Shared workload for Criterion and native profiling.

#![allow(clippy::expect_used, clippy::panic)]

use earley_parsing_core::parser::resumable::{
    BoundedCst, BoundedTokenLattice, BoundedTokenLatticeBuilder, ForestTraversalSession, LeoMode,
    NonterminalId, ParseCapProfile, PrepareSession, PreparedGrammar, PreparedTerminal,
    PreparedTextLanguage, RawProduction, RawSymbol, Recognition, ResumeOutcome, SourceIdentity,
    TerminalId, TerminalKey, TerminalOutcome, TextParseSession, TokenEdge,
};
use earley_parsing_core::test_util::Tok;
use sha2::{Digest, Sha256};
use std::num::NonZeroU32;
use std::sync::Arc;

const FUEL: NonZeroU32 = NonZeroU32::new(1024).expect("positive fuel");

pub const SIZES: [usize; 2] = [48, 192];

pub struct Workload {
    language: Arc<PreparedTextLanguage<Tok>>,
    caps: ParseCapProfile,
    pub(super) source: SourceIdentity,
}

pub fn grammar(symbols: usize) -> PreparedGrammar<Tok> {
    PreparedGrammar::new(
        NonterminalId(0),
        Box::new([PreparedTerminal::normal(TerminalKey::new(Box::from(
            &b"a"[..],
        )))]),
        Box::new([RawProduction {
            lhs: NonterminalId(0),
            rhs: vec![RawSymbol::Terminal(TerminalId(0)); symbols].into_boxed_slice(),
        }]),
        Box::new([]),
        Box::new([]),
    )
}

pub fn prepare(grammar: PreparedGrammar<Tok>, caps: ParseCapProfile) -> PreparedTextLanguage<Tok> {
    let mut prepare = PrepareSession::new(grammar, caps);
    while matches!(prepare.resume(FUEL), ResumeOutcome::Yielded { .. }) {}
    let TerminalOutcome::Completed(prepared) =
        prepare.into_terminal().expect("terminal preparation")
    else {
        panic!("preparation did not succeed");
    };
    prepared
}

impl Workload {
    pub(super) fn new(symbols: usize) -> Self {
        Self::with_caps(symbols, ParseCapProfile::default())
    }

    pub(super) fn with_caps(symbols: usize, caps: ParseCapProfile) -> Self {
        Self::with_grammar(symbols, caps, grammar(symbols))
    }

    pub(super) fn with_grammar(
        symbols: usize,
        caps: ParseCapProfile,
        grammar: PreparedGrammar<Tok>,
    ) -> Self {
        let language = Arc::new(prepare(grammar, caps.clone()));
        let source_digest = Sha256::digest(vec![b'a'; symbols]);
        let source = SourceIdentity::from_digest(symbols, source_digest.into());
        Self {
            language,
            caps,
            source,
        }
    }

    pub(super) fn check(&self, cst: &BoundedCst<Tok>) {
        assert!(cst.accepted());
        assert_eq!(cst.derivations(), 1);
        assert!(!cst.overflowed());
        assert_eq!(cst.events().len(), self.source.len() + 2);
    }

    pub(super) fn lattice(&self) -> BoundedTokenLattice<Tok> {
        self.lattice_from_spans(self.source, (0..self.source.len()).map(|i| (i, i + 1)))
    }

    pub(super) fn lattice_from_spans(
        &self,
        source: SourceIdentity,
        spans: impl IntoIterator<Item = (usize, usize)>,
    ) -> BoundedTokenLattice<Tok> {
        let mut lattice =
            BoundedTokenLatticeBuilder::new(&self.language, source, self.caps.clone())
                .expect("lattice builder");
        for (start, end) in spans {
            lattice
                .push(TokenEdge::new(TerminalId(0), start, end))
                .expect("bounded token edge");
        }
        lattice.finish()
    }

    pub(super) fn recognize(&self, lattice: BoundedTokenLattice<Tok>) -> Recognition<Tok> {
        self.recognize_with_leo(lattice, None)
    }

    pub(super) fn recognize_with_leo(
        &self,
        lattice: BoundedTokenLattice<Tok>,
        mode: Option<LeoMode>,
    ) -> Recognition<Tok> {
        let mut parse = TextParseSession::builder()
            .language(Arc::clone(&self.language))
            .lattice(lattice)
            .caps(self.caps.clone())
            .maybe_leo(mode)
            .build()
            .expect("recognition session");
        while matches!(parse.resume(FUEL), ResumeOutcome::Yielded { .. }) {}
        let TerminalOutcome::Completed(recognized) =
            parse.into_terminal().expect("terminal recognition")
        else {
            panic!("recognition did not succeed");
        };
        recognized
    }

    pub(super) fn traverse(&self, recognized: Recognition<Tok>) -> BoundedCst<Tok> {
        let mut traversal =
            ForestTraversalSession::new(recognized, self.caps.clone()).expect("traversal session");
        while matches!(traversal.resume(FUEL), ResumeOutcome::Yielded { .. }) {}
        let TerminalOutcome::Completed(cst) =
            traversal.into_terminal().expect("terminal traversal")
        else {
            panic!("traversal did not succeed");
        };
        cst
    }

    pub(super) fn run(&self) -> (usize, BoundedCst<Tok>) {
        let recognized = self.recognize(self.lattice());
        (recognized.transitions(), self.traverse(recognized))
    }
}

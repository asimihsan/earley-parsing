// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! A non-diagram block language exercises insertion, comment policy and moves.

#![allow(clippy::expect_used)]

use bolero::generator::gen_arbitrary;
use earley_parsing_core::cst::CstOptions;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::{GrammarBuilder, TextParseOptions};
use earley_parsing_helpers::lex::{
    LineCommentPrefixFollow, scan_line_comment_with_prefix,
    strings::{QuotedStringScanConfig, scan_quoted_string_lenient},
};
use earley_parsing_helpers::local_lexing::{
    SourceRole, TextLanguageKit, TextLexerKitBuilder, TriviaProfileBasic, trivia_profile_basic,
};
use earley_parsing_helpers::source_edit::{
    Edit, EditPlan, Fragment, LexicalOrigin, LexicalPiece, MappingKind, SourceLayout,
    TrailingTriviaDecision, TrailingTriviaPolicy,
};
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Open,
    Close,
    Newline,
    StringLit,
    Ws,
    HashComment,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn scan_hash(bytes: &[u8], start: usize) -> Option<usize> {
    scan_line_comment_with_prefix(
        bytes,
        start,
        b"#",
        LineCommentPrefixFollow::WhitespaceOrLineEnd,
    )
}

fn scan_string(bytes: &[u8], start: usize) -> Option<usize> {
    scan_quoted_string_lenient(
        bytes,
        start,
        QuotedStringScanConfig::double_quote_no_newlines(),
    )
}

fn parse_layout(source: &str) -> SourceLayout<Tok> {
    let mut builder = GrammarBuilder::new("Doc").expect("grammar name");
    let start = builder.start();
    let body = builder.nt("Body").expect("body name");
    builder.rule(start).rhs([
        Symbol::T(Tok::Open),
        Symbol::T(Tok::Newline),
        Symbol::N(body),
        Symbol::T(Tok::Close),
        Symbol::T(Tok::Newline),
    ]);
    builder
        .rule(body)
        .rhs([])
        .alt([Symbol::T(Tok::Newline), Symbol::N(body)])
        .alt([
            Symbol::T(Tok::StringLit),
            Symbol::T(Tok::Newline),
            Symbol::N(body),
        ]);
    let grammar = builder.build().expect("grammar");
    let profile = TriviaProfileBasic::new()
        .with_horizontal_ws(Tok::Ws)
        .with_newline(Tok::Newline);
    let kit = trivia_profile_basic(
        TextLexerKitBuilder::new(),
        profile,
        [Tok::Ws, Tok::HashComment],
    )
    .scanner_bytes_option_with_source_role(Tok::HashComment, scan_hash, SourceRole::LineComment)
    .lexer(|lexer| {
        lexer
            .single_byte(Tok::Open, b'{')
            .single_byte(Tok::Close, b'}')
            .scanner_bytes_option(Tok::StringLit, scan_string)
    })
    .build();
    let mut language = TextLanguageKit::new(grammar, kit);
    let parsed = language
        .parse_text_unbounded(
            source,
            TextParseOptions::builder()
                .return_forest(true)
                .compute_parse_count(false)
                .build(),
        )
        .expect("small language parser");
    assert!(parsed.accepted, "small language accepts {source:?}");
    let cst = parsed
        .cst(language.grammar(), source, CstOptions::default())
        .expect("selected CST");
    language.source_layout(source, &cst).expect("source layout")
}

struct HashAttachment;

impl TrailingTriviaPolicy<Tok> for HashAttachment {
    fn classify(&self, piece: LexicalPiece<Tok>) -> TrailingTriviaDecision {
        if piece.kind() == Tok::HashComment
            && piece.role() == Some(SourceRole::LineComment)
            && piece.origin() == LexicalOrigin::SkippedTrivia
        {
            TrailingTriviaDecision::Attach
        } else {
            TrailingTriviaDecision::Packed
        }
    }
}

struct SmallCase {
    newline: &'static str,
    label: &'static str,
}

impl SmallCase {
    fn from_raw(raw: [u8; 2]) -> Self {
        const LABELS: [&str; 4] = ["a", "é", "東京", "🐑"];
        Self {
            newline: if raw[0] & 1 == 0 { "\n" } else { "\r\n" },
            label: LABELS[usize::from(raw[1]) % LABELS.len()],
        }
    }

    /// Generic insertion and relocation preserve syntax, quoted hash text,
    /// attached comments and every moved byte's original-source mapping.
    fn editing_law(&self) {
        let nl = self.newline;
        let original = format!("{{{nl}{nl}\"{} # inside\" # tail{nl}}}{nl}", self.label);
        let layout = parse_layout(&original);
        let statement_span = layout
            .pieces()
            .iter()
            .find(|piece| piece.kind() == Tok::StringLit)
            .expect("one string statement")
            .span();
        let attached = layout
            .attached_statement_line(statement_span, &HashAttachment)
            .expect("hash comment attaches");
        assert!(attached.attached_comment().is_some());
        let source = layout.source();
        let at = 1 + nl.len();
        let insertion = Edit::replace(
            source.slice(at..at).expect("blank-line boundary"),
            vec![
                Fragment::Retain(attached.statement()),
                Fragment::Retain(attached.trailing()),
                Fragment::Insert(nl.to_owned()),
            ],
        );
        let deletion = Edit::replace(attached.full_line(), Vec::new());
        let move_plan = EditPlan::compose(source, vec![insertion, deletion]).expect("move plan");
        let moved = source
            .slice(statement_span.start()..attached.trailing().span().end())
            .expect("statement and comment");
        for piece in move_plan.mapping().range(moved).expect("provenance") {
            let MappingKind::Relocated { candidate } = piece.kind() else {
                panic!("moved bytes must retain provenance");
            };
            assert_eq!(
                &original[piece.original().as_range()],
                &move_plan.candidate()[candidate.as_range()]
            );
        }
        assert!(
            move_plan
                .candidate()
                .contains(&format!("\"{} # inside\" # tail", self.label))
        );
        parse_layout(move_plan.candidate());

        let empty = parse_layout(&format!("{{{nl}}}{nl}"));
        let empty_source = empty.source();
        let edit = Edit::replace(
            empty_source
                .slice(at..at)
                .expect("block insertion boundary"),
            vec![Fragment::Insert(format!("\"{}\"{nl}", self.label))],
        );
        let insert_plan = EditPlan::compose(empty_source, vec![edit]).expect("insertion plan");
        parse_layout(insert_plan.candidate());
    }
}

#[test]
fn non_diagram_editing_proptest() {
    TestRunner::new(Config {
        cases: 24,
        ..Config::default()
    })
    .run(&any::<[u8; 2]>(), |raw| {
        SmallCase::from_raw(raw).editing_law();
        Ok(())
    })
    .expect("generic small-language editing law");
}

#[test]
fn non_diagram_editing_bolero() {
    bolero::check!()
        .with_iterations(24)
        .with_generator(gen_arbitrary::<[u8; 2]>())
        .for_each(|&raw| SmallCase::from_raw(raw).editing_law());
}

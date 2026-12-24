// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! A non-diagram grammar proves source roles and physical-line ownership.

use earley_parsing_core::cst::CstOptions;
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::{GrammarBuilder, Span, TextParseOptions};
use earley_parsing_helpers::lex::{
    LineCommentPrefixFollow, scan_line_comment_with_prefix,
    strings::{QuotedStringScanConfig, scan_quoted_string_lenient},
    trivia_scanners::scan_horizontal_ws,
};
use earley_parsing_helpers::local_lexing::{
    SourceRole, TableTerminalLexBuilder, TextLanguageKit, TextLexerKit, TextLexerKitBuilder,
    TriviaProfileBasic, trivia_profile_basic,
};
use earley_parsing_helpers::source_edit::{
    LayoutError, LexicalOrigin, LineEndingError, PhysicalLineEnding, SourceLayout,
};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Open,
    Close,
    Newline,
    StringLit,
    Ws,
    WsAlt,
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

fn scan_hash_until_close(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start) != Some(&b'#') {
        return None;
    }
    bytes[start..]
        .iter()
        .position(|byte| *byte == b'}')
        .map(|length| start + length)
}

#[allow(
    clippy::expect_used,
    reason = "fixture construction must yield one accepted CST"
)]
fn parse_layout(
    source: &str,
    edit_roles: impl FnOnce(&mut Vec<(Tok, SourceRole)>),
) -> Result<SourceLayout<Tok>, LayoutError<Tok>> {
    let mut builder = GrammarBuilder::new("Doc").expect("grammar name");
    let start = builder.start();
    builder.rule(start).rhs([
        Symbol::T(Tok::Open),
        Symbol::T(Tok::Newline),
        Symbol::T(Tok::Newline),
        Symbol::T(Tok::StringLit),
        Symbol::T(Tok::Newline),
        Symbol::T(Tok::Close),
        Symbol::T(Tok::Newline),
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
        .expect("text parser");
    assert!(parsed.accepted, "small language accepts {source:?}");
    let cst = parsed
        .cst(
            language.grammar(),
            source,
            CstOptions {
                include_epsilons: false,
                include_internal: false,
            },
        )
        .expect("selected CST");
    let mut roles = language.source_roles().to_vec();
    edit_roles(&mut roles);
    let mut lexer = language.lexer().clone();
    SourceLayout::from_cst(
        source,
        &cst,
        language.grammar(),
        &mut lexer,
        language.lex_config(),
        &roles,
    )
}

#[test]
fn significant_newlines_and_hash_comments_share_one_lexer_registration() {
    let source = "{\r\n# lead\r\n\"# éinside\" # tail\r\n}\r\n";
    let layout = parse_layout(source, |_| {}).expect("all source bytes classified");
    let mut next = 0;
    for piece in layout.pieces() {
        assert_eq!(piece.span().start(), next);
        next = piece.span().end();
    }
    assert_eq!(next, source.len());
    assert_eq!(
        layout
            .pieces()
            .iter()
            .filter(|piece| {
                piece.role() == Some(SourceRole::LineComment)
                    && piece.origin() == LexicalOrigin::SkippedTrivia
            })
            .count(),
        2
    );
    assert_eq!(
        layout
            .pieces()
            .iter()
            .filter(|piece| {
                piece.kind() == Tok::Newline
                    && piece.role() == Some(SourceRole::PhysicalNewline)
                    && piece.origin() == LexicalOrigin::Grammar
            })
            .count(),
        4
    );
    let quoted = layout
        .pieces()
        .iter()
        .find(|piece| piece.kind() == Tok::StringLit)
        .expect("selected quoted terminal");
    assert_eq!(&source[quoted.span().as_range()], "\"# éinside\"");
    assert_eq!(layout.lines().len(), 5);
    let line = layout
        .line_at(quoted.span().start())
        .expect("quoted source line");
    assert_eq!(
        &source[line.content_span().as_range()],
        "\"# éinside\" # tail"
    );
    assert_eq!(line.ending(), Some(PhysicalLineEnding::CrLf));
    assert_eq!(
        layout.uniform_line_ending().expect("uniform CRLF"),
        PhysicalLineEnding::CrLf
    );
    let comment = layout
        .pieces()
        .iter()
        .find(|piece| {
            piece.role() == Some(SourceRole::LineComment)
                && piece.span().start() > quoted.span().end()
        })
        .expect("trailing comment");
    assert!(
        layout
            .is_role_covered(
                Span::new(quoted.span().end(), comment.span().start()),
                SourceRole::HorizontalWhitespace,
            )
            .expect("space interval")
    );
    assert!(matches!(
        layout.line_at(source.find('é').expect("accent") + 1),
        Err(LayoutError::InvalidLineOffset { .. })
    ));
}

#[test]
fn mixed_and_bare_cr_line_endings_have_exact_typed_causes() {
    let mixed = parse_layout("{\n# lead\r\n\"value\"\n}\n", |_| {}).expect("mixed source parses");
    assert!(matches!(
        mixed.uniform_line_ending(),
        Err(LineEndingError::Mixed {
            first_kind: PhysicalLineEnding::Lf,
            conflicting_kind: PhysicalLineEnding::CrLf,
            ..
        })
    ));
    let bare_cr = parse_layout("{\r# lead\r\"value\"\r}\r", |_| {}).expect("bare CR source parses");
    assert!(matches!(
        bare_cr.uniform_line_ending(),
        Err(LineEndingError::BareCarriageReturn { at }) if at == Span::new(1, 2)
    ));
}

#[test]
fn missing_comment_role_is_refused_before_gap_classification() {
    let source = "{\n# lead\n\"# inside\"\n}\n";
    let error = parse_layout(source, |roles| {
        roles.retain(|(kind, _)| *kind != Tok::HashComment);
    })
    .expect_err("parser-skipped comment must have one source role");
    assert_eq!(
        error,
        LayoutError::UnregisteredTriviaRole {
            kind: Tok::HashComment
        }
    );
}

#[test]
fn parser_priority_and_terminal_order_choose_the_same_trivia_as_source_layout() {
    for (higher_alt_priority, expected) in [(true, Tok::WsAlt), (false, Tok::Ws)] {
        let mut builder = GrammarBuilder::new("Doc").expect("grammar name");
        let start = builder.start();
        builder
            .rule(start)
            .rhs([Symbol::T(Tok::Open), Symbol::T(Tok::Close)]);
        let grammar = builder.build().expect("grammar");
        let kit = TextLexerKitBuilder::new()
            .scanner_bytes_option_with_source_role(
                Tok::Ws,
                scan_horizontal_ws,
                SourceRole::HorizontalWhitespace,
            )
            .scanner_bytes_option_with_source_role(
                Tok::WsAlt,
                scan_horizontal_ws,
                SourceRole::Whitespace,
            )
            .lexer(|lexer| {
                lexer
                    .single_byte(Tok::Open, b'{')
                    .single_byte(Tok::Close, b'}')
            })
            .lex_config(|config| {
                let config = config.canonicalize_trivia([Tok::Ws, Tok::WsAlt]);
                if higher_alt_priority {
                    config.add_priority(Tok::WsAlt, 1)
                } else {
                    config
                }
            })
            .build();
        let mut language = TextLanguageKit::new(grammar, kit);
        let source = "{ }";
        let parsed = language
            .parse_text_unbounded(
                source,
                TextParseOptions::builder()
                    .return_forest(true)
                    .compute_parse_count(false)
                    .build(),
            )
            .expect("text parser");
        assert!(parsed.accepted);
        let cst = parsed
            .cst(language.grammar(), source, CstOptions::default())
            .expect("selected CST");
        let layout = language.source_layout(source, &cst).expect("source layout");
        let skipped = layout
            .pieces()
            .iter()
            .filter(|piece| piece.origin() == LexicalOrigin::SkippedTrivia)
            .collect::<Vec<_>>();
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].kind(), expected);
    }
}

#[test]
fn raw_scanner_override_and_builder_replacement_invalidate_source_roles() {
    let same_builder = TextLexerKitBuilder::new()
        .whitespace_trivia(Tok::Ws)
        .lexer(|lexer| {
            lexer
                .scanner_bytes_option(Tok::Ws, scan_hash_until_close)
                .single_byte(Tok::Open, b'{')
                .single_byte(Tok::Close, b'}')
        })
        .build();
    let replacement_builder = TextLexerKitBuilder::new()
        .scanner_bytes_option_with_source_role(
            Tok::Ws,
            scan_horizontal_ws,
            SourceRole::HorizontalWhitespace,
        )
        .lexer(|lexer| {
            lexer
                .single_byte(Tok::Open, b'{')
                .single_byte(Tok::Close, b'}')
        })
        .lex_config(|config| config.canonicalize_trivia([Tok::Ws]))
        .lexer(|_| {
            TableTerminalLexBuilder::new()
                .scanner_bytes_option(Tok::Ws, scan_hash_until_close)
                .single_byte(Tok::Open, b'{')
                .single_byte(Tok::Close, b'}')
        })
        .build();

    for kit in [same_builder, replacement_builder] {
        assert_eq!(kit.source_roles(), []);
        assert_unregistered_hash_trivia(kit);
    }
}

#[allow(
    clippy::expect_used,
    reason = "fixture must parse before layout refusal"
)]
fn assert_unregistered_hash_trivia(kit: TextLexerKit<Tok>) {
    let mut builder = GrammarBuilder::new("Doc").expect("grammar name");
    let start = builder.start();
    builder
        .rule(start)
        .rhs([Symbol::T(Tok::Open), Symbol::T(Tok::Close)]);
    let grammar = builder.build().expect("grammar");
    let mut language = TextLanguageKit::new(grammar, kit);
    let source = "{# note}";
    let parsed = language
        .parse_text_unbounded(
            source,
            TextParseOptions::builder()
                .return_forest(true)
                .compute_parse_count(false)
                .build(),
        )
        .expect("text parser");
    assert!(
        parsed.accepted,
        "replacement scanner must parse the hash trivia"
    );
    let cst = parsed
        .cst(language.grammar(), source, CstOptions::default())
        .expect("selected CST");
    assert!(matches!(
        language.source_layout(source, &cst),
        Err(LayoutError::UnregisteredTriviaRole { kind: Tok::Ws })
    ));
}

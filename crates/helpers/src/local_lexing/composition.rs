// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Thin composition helpers for recurring local-lexing setup patterns.
//!
//! These helpers deliberately stay close to the existing builder APIs:
//! - they do not assign priorities automatically,
//! - they do not hide cohort ordering, and
//! - callers can still mix helper and raw builder calls freely.
//!
//! ## Before / after (`trivia_profile_basic`)
//!
//! Before:
//! ```rust
//! # use std::fmt;
//! # use earley_parsing_helpers::local_lexing::TextLexerKitBuilder;
//! # use earley_parsing_helpers::lex::trivia_scanners::{
//! #   scan_block_comment, scan_horizontal_ws, scan_line_comment, scan_newline
//! # };
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! # enum Tok { Ws, Newline, LineComment, BlockComment }
//! # impl fmt::Display for Tok {
//! #   fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
//! # }
//! let _kit = TextLexerKitBuilder::new()
//!     .lexer(|b| {
//!         b.scanner_bytes_option(Tok::Ws, scan_horizontal_ws)
//!             .scanner_bytes_option(Tok::LineComment, scan_line_comment)
//!             .scanner_bytes_option(Tok::BlockComment, scan_block_comment)
//!             .scanner_bytes_option(Tok::Newline, scan_newline)
//!     })
//!     .lex_config(|b| b.add_trivia_terminals([Tok::Ws, Tok::LineComment, Tok::BlockComment]));
//! ```
//!
//! After:
//! ```rust
//! # use std::fmt;
//! # use earley_parsing_helpers::local_lexing::{
//! #   trivia_profile_basic, TextLexerKitBuilder, TriviaProfileBasic
//! # };
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
//! # enum Tok { Ws, Newline, LineComment, BlockComment }
//! # impl fmt::Display for Tok {
//! #   fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{self:?}") }
//! # }
//! let profile = TriviaProfileBasic::new()
//!     .with_horizontal_ws(Tok::Ws)
//!     .with_newline(Tok::Newline)
//!     .with_line_comment(Tok::LineComment)
//!     .with_block_comment(Tok::BlockComment);
//!
//! let _kit = trivia_profile_basic(
//!     TextLexerKitBuilder::new(),
//!     profile,
//!     [Tok::Ws, Tok::LineComment, Tok::BlockComment],
//! );
//! ```
//!
//! ## Migration notes
//!
//! Adopt these helpers incrementally:
//! 1. Replace only boilerplate sections (trivia/cohort setup).
//! 2. Keep language-specific scanners and priority policy local.
//! 3. Mix helper calls with raw `.lexer(...)` / `.lex_config(...)` calls as needed.
//!
//! ## When not to use
//!
//! Prefer explicit builder calls when:
//! - trivia handling is intentionally non-standard (for example nested comments),
//! - tokenization relies on custom scanner ordering that should be shown inline,
//! - or review clarity is better with direct calls at each registration site.

use super::{LexConfigBuilder, SourceRole, TextLexerKitBuilder};
use crate::lex::trivia_scanners::{
    scan_ascii_ws, scan_backslash_newline_continuation, scan_block_comment, scan_horizontal_ws,
    scan_line_comment, scan_newline,
};
use earley_parsing_core::TokenKind;

/// Token mapping for the v1 "basic trivia" setup.
///
/// Every field is optional so language crates can opt into only the scanners
/// they need. For example:
/// - JSON text-mode can configure only `ascii_whitespace`,
/// - a newline-sensitive language can scan horizontal space, line breaks and comments separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TriviaProfileBasic<K>
where
    K: TokenKind,
{
    /// Token kind for one scanner that matches all ASCII whitespace.
    pub ascii_whitespace: Option<K>,
    /// Token kind for horizontal whitespace scanner (`' '`, `'\t'`).
    pub horizontal_ws: Option<K>,
    /// Token kind for newline scanner (`\n`, `\r\n`, `\r`).
    pub newline: Option<K>,
    /// Token kind for `// ...` line comments.
    pub line_comment: Option<K>,
    /// Token kind for `/* ... */` block comments.
    pub block_comment: Option<K>,
    /// Token kind for backslash-newline logical continuations.
    pub line_continuation: Option<K>,
}

impl<K> TriviaProfileBasic<K>
where
    K: TokenKind,
{
    /// Create an empty profile.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ascii_whitespace: None,
            horizontal_ws: None,
            newline: None,
            line_comment: None,
            block_comment: None,
            line_continuation: None,
        }
    }

    /// Enable all-ASCII-whitespace scanner registration.
    #[must_use]
    pub const fn with_ascii_whitespace(mut self, kind: K) -> Self {
        self.ascii_whitespace = Some(kind);
        self
    }

    /// Enable horizontal-whitespace scanner registration.
    #[must_use]
    pub const fn with_horizontal_ws(mut self, kind: K) -> Self {
        self.horizontal_ws = Some(kind);
        self
    }

    /// Enable newline scanner registration.
    #[must_use]
    pub const fn with_newline(mut self, kind: K) -> Self {
        self.newline = Some(kind);
        self
    }

    /// Enable line-comment scanner registration.
    #[must_use]
    pub const fn with_line_comment(mut self, kind: K) -> Self {
        self.line_comment = Some(kind);
        self
    }

    /// Enable block-comment scanner registration.
    #[must_use]
    pub const fn with_block_comment(mut self, kind: K) -> Self {
        self.block_comment = Some(kind);
        self
    }

    /// Enable backslash-newline continuation scanner registration.
    #[must_use]
    pub const fn with_line_continuation(mut self, kind: K) -> Self {
        self.line_continuation = Some(kind);
        self
    }
}

/// Apply a standard trivia scanner profile and trivia canonicalization setup.
///
/// Ordering remains explicit:
/// - this function emits scanner registrations in fixed field order
///   (`ascii_whitespace`, `horizontal_ws`, `newline`, `line_comment`,
///   `block_comment`, `line_continuation`),
/// - and call-site order with additional `.lexer(...)` calls still controls
///   final "last registration wins" behavior per token kind.
///   To override one default scanner, re-register that token in a later
///   `.lexer(...)` call after invoking this helper.
///
/// This helper does not assign priorities.
#[must_use]
pub fn trivia_profile_basic<K>(
    kit: TextLexerKitBuilder<K>,
    profile: TriviaProfileBasic<K>,
    trivia_terminals: impl IntoIterator<Item = K>,
) -> TextLexerKitBuilder<K>
where
    K: TokenKind,
{
    let mut kit = kit;
    if let Some(kind) = profile.ascii_whitespace {
        kit =
            kit.scanner_bytes_option_with_source_role(kind, scan_ascii_ws, SourceRole::Whitespace);
    }
    if let Some(kind) = profile.horizontal_ws {
        kit = kit.scanner_bytes_option_with_source_role(
            kind,
            scan_horizontal_ws,
            SourceRole::HorizontalWhitespace,
        );
    }
    if let Some(kind) = profile.newline {
        kit = kit.scanner_bytes_option_with_source_role(
            kind,
            scan_newline,
            SourceRole::PhysicalNewline,
        );
    }
    if let Some(kind) = profile.line_comment {
        kit = kit.scanner_bytes_option_with_source_role(
            kind,
            scan_line_comment,
            SourceRole::LineComment,
        );
    }
    if let Some(kind) = profile.block_comment {
        kit = kit.scanner_bytes_option_with_source_role(
            kind,
            scan_block_comment,
            SourceRole::BlockComment,
        );
    }
    if let Some(kind) = profile.line_continuation {
        kit = kit.scanner_bytes_option_with_source_role(
            kind,
            scan_backslash_newline_continuation,
            SourceRole::LineContinuation,
        );
    }

    kit.lex_config(|config| config.add_trivia_terminals(trivia_terminals))
}

/// Add a keyword-vs-identifier cohort using a compact function form.
///
/// This helper is equivalent to [`LexConfigBuilder::add_keyword_ident_cohort`]
/// and intentionally leaves priority decisions to explicit caller code.
#[must_use]
pub fn keyword_group<K>(
    config: LexConfigBuilder<K>,
    ident: K,
    keywords: impl IntoIterator<Item = K>,
) -> LexConfigBuilder<K>
where
    K: TokenKind,
{
    config.add_keyword_ident_cohort(ident, keywords)
}

/// Add an operator-family cohort using a compact function form.
///
/// This helper is equivalent to [`LexConfigBuilder::add_operator_cohort`] and
/// intentionally does not infer priorities.
#[must_use]
pub fn operator_group<K>(
    config: LexConfigBuilder<K>,
    operators: impl IntoIterator<Item = K>,
) -> LexConfigBuilder<K>
where
    K: TokenKind,
{
    config.add_operator_cohort(operators)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{TriviaProfileBasic, keyword_group, operator_group, trivia_profile_basic};
    use earley_parsing_core::grammar::Symbol;
    use earley_parsing_core::local_lexing::{LongestThenPriority, TerminalLex};
    use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
    use std::fmt;

    use crate::local_lexing::{SourceRole, TextLexerKitBuilder};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        Ws,
        Newline,
        LineComment,
        BlockComment,
        Continuation,
        Ident,
        IfKw,
        Eq,
        EqEq,
    }

    impl fmt::Display for Tok {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{self:?}")
        }
    }

    fn parse_options() -> TextParseOptions {
        TextParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build()
    }

    fn scan_ident_ascii(bytes: &[u8], start: usize) -> Option<usize> {
        let mut end = start;
        if end >= bytes.len() || !bytes[end].is_ascii_lowercase() {
            return None;
        }
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_lowercase() {
            end += 1;
        }
        Some(end)
    }

    fn scan_never(_bytes: &[u8], _start: usize) -> Option<usize> {
        None
    }

    #[test]
    fn keyword_group_keeps_priority_policy_explicit() {
        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        let unreachable = builder.nt("Unreachable").unwrap();
        builder.rule(s).rhs([Symbol::T(Tok::Ident)]);
        builder.rule(unreachable).rhs([Symbol::T(Tok::IfKw)]);
        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);

        let kit = TextLexerKitBuilder::new()
            .lexer(|b| {
                b.scanner_bytes_option(Tok::Ident, scan_ident_ascii)
                    .byte_literal(Tok::IfKw, b"if")
            })
            .lex_config(|b| keyword_group(b, Tok::Ident, [Tok::IfKw]).add_priority(Tok::IfKw, 10))
            .build();
        let (mut lexer, lex) = kit.into_parts();
        let mut selector = LongestThenPriority;
        let result = parser
            .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, parse_options())
            .unwrap();
        assert!(!result.accepted);

        let kit = TextLexerKitBuilder::new()
            .lexer(|b| {
                b.scanner_bytes_option(Tok::Ident, scan_ident_ascii)
                    .byte_literal(Tok::IfKw, b"if")
            })
            .lex_config(|b| keyword_group(b, Tok::Ident, [Tok::IfKw]).add_priority(Tok::Ident, 10))
            .build();
        let (mut lexer, lex) = kit.into_parts();
        let mut selector = LongestThenPriority;
        let result = parser
            .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, parse_options())
            .unwrap();
        assert!(result.accepted);
    }

    #[test]
    fn operator_group_preserves_overlap_behavior_under_maximal_munch() {
        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        let unreachable = builder.nt("Unreachable").unwrap();
        builder
            .rule(s)
            .rhs([Symbol::T(Tok::Eq), Symbol::T(Tok::Eq)]);
        builder.rule(unreachable).rhs([Symbol::T(Tok::EqEq)]);
        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);

        let kit = TextLexerKitBuilder::new()
            .lexer(|b| b.byte_literal(Tok::EqEq, b"==").single_byte(Tok::Eq, b'='))
            .lex_config(|b| operator_group(b, [Tok::Eq, Tok::EqEq]))
            .build();
        let (mut lexer, lex) = kit.into_parts();
        let mut selector = LongestThenPriority;
        let result = parser
            .parse_text_unbounded("==", &mut lexer, &mut selector, &lex, parse_options())
            .unwrap();
        assert!(!result.accepted);
    }

    #[test]
    fn trivia_profile_basic_obeys_callsite_registration_order() {
        let profile = TriviaProfileBasic::new()
            .with_horizontal_ws(Tok::Ws)
            .with_newline(Tok::Newline)
            .with_line_comment(Tok::LineComment)
            .with_block_comment(Tok::BlockComment)
            .with_line_continuation(Tok::Continuation);

        let kit = trivia_profile_basic(
            TextLexerKitBuilder::new(),
            profile,
            [
                Tok::Ws,
                Tok::Newline,
                Tok::LineComment,
                Tok::BlockComment,
                Tok::Continuation,
            ],
        )
        .lexer(|b| b.scanner_bytes_option(Tok::LineComment, scan_never))
        .build();
        assert!(
            kit.source_roles()
                .iter()
                .all(|(kind, _)| *kind != Tok::LineComment),
            "raw scanner override must invalidate the old comment role"
        );
        let (mut lexer, _lex) = kit.into_parts();
        let mut out = Vec::new();
        lexer.lex_at(&Tok::LineComment, "// note", 0, &mut out);
        assert_eq!(out, [] as [earley_parsing_core::Lexed<Tok>; 0]);

        let kit = trivia_profile_basic(
            TextLexerKitBuilder::new()
                .lexer(|b| b.scanner_bytes_option(Tok::LineComment, scan_never)),
            profile,
            [
                Tok::Ws,
                Tok::Newline,
                Tok::LineComment,
                Tok::BlockComment,
                Tok::Continuation,
            ],
        )
        .build();
        assert!(
            kit.source_roles()
                .iter()
                .any(|(kind, role)| *kind == Tok::LineComment && *role == SourceRole::LineComment)
        );
        let (mut lexer, _lex) = kit.into_parts();
        out.clear();
        lexer.lex_at(&Tok::LineComment, "// note", 0, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].kind, Tok::LineComment);
    }

    #[test]
    fn trivia_profile_basic_can_register_ascii_whitespace_only() {
        let profile = TriviaProfileBasic::new().with_ascii_whitespace(Tok::Ws);
        let kit = trivia_profile_basic(TextLexerKitBuilder::new(), profile, [Tok::Ws]).build();
        let (mut lexer, _lex) = kit.into_parts();

        let mut out = Vec::new();
        lexer.lex_at(&Tok::Ws, " \t\r\nx", 0, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].end, 4);
    }

    #[test]
    fn trivia_profile_basic_can_register_line_continuations() {
        let profile = TriviaProfileBasic::new().with_line_continuation(Tok::Continuation);
        let kit =
            trivia_profile_basic(TextLexerKitBuilder::new(), profile, [Tok::Continuation]).build();
        let (mut lexer, _lex) = kit.into_parts();

        let mut out = Vec::new();
        lexer.lex_at(&Tok::Continuation, "\\\nnext", 0, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].end, 2);
    }
}

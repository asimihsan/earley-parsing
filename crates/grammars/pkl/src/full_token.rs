// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Rich token representation for Pkl parsing.
//!
//! The core Earley engine parses over a token kind type (`TokenKind`). Pkl
//! requires additional “gap” metadata to enforce same-line constraints, so the
//! Pkl frontend carries both:
//! - a `base_kind` aligned to upstream token inventory ([`PklTok`]), and
//! - a `parse_kind` computed by preprocessing ([`PklParseTok`]).

use crate::GapInfo;
use crate::PklTok;
use crate::parse_kind::PklParseTok;
use earley_parsing_core::Span;

/// A Pkl token enriched with gap metadata and a derived parse kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullToken {
    /// The upstream-aligned token kind (semantic kind).
    pub base_kind: PklTok,
    /// The token kind used for grammar parsing after applying splitting rules.
    pub parse_kind: PklParseTok,
    /// Span of this token in the source input.
    pub span: Span,
    /// Optional raw lexeme text from the lexer.
    ///
    /// When `None`, consumers that need lexeme strings should slice them from
    /// the original input using `span`.
    pub lexeme: Option<String>,
    /// Gap metadata relative to the previous significant token.
    pub gap: GapInfo,
}

impl FullToken {
    /// Construct a new [`FullToken`], defaulting `parse_kind` to `Base(base_kind)`.
    #[must_use]
    pub fn new(base_kind: PklTok, span: Span, lexeme: impl Into<String>, gap: GapInfo) -> Self {
        Self {
            base_kind,
            parse_kind: PklParseTok::Base(base_kind),
            span,
            lexeme: Some(lexeme.into()),
            gap,
        }
    }

    /// Construct a new [`FullToken`] without storing a lexeme string.
    ///
    /// Prefer this constructor in hot-path token-stream lexers.
    #[must_use]
    pub const fn new_without_lexeme(base_kind: PklTok, span: Span, gap: GapInfo) -> Self {
        Self {
            base_kind,
            parse_kind: PklParseTok::Base(base_kind),
            span,
            lexeme: None,
            gap,
        }
    }
}

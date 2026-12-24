// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Token kinds and input-token ergonomics for the Earley parser.
//!
//! The core grammar always deals in **token kinds** (think enum variants), while
//! parser input can be either raw kinds or richer lexical tokens that carry
//! span/lexeme metadata. This module makes that split explicit via:
//! - [`TokenKind`] for grammar terminals,
//! - [`LexToken`] for lexer output,
//! - [`TokenLike`] to unify input handling.

use crate::Span;
use std::fmt::{Debug, Display};
use std::hash::Hash;

/// Everything a **token kind** must support for the Earley parser.
///
/// This trait is automatically implemented for any type that satisfies the
/// required bounds. Library users don't need to manually implement this trait
/// for their token kinds - it's implemented via a blanket implementation.
///
/// # Required Bounds
/// - `Copy`: token kinds are lightweight tags and are copied during parsing operations
/// - `Eq`: token equality is needed for grammar symbol matching
/// - `Hash`: token kinds are used as keys in hash maps and sets
/// - `Debug`: debug formatting is needed for tracing and error reporting
/// - `Display`: shown in pretty-printed grammars and charts
///
/// # Example
/// ```rust
/// use earley_parsing_core::TokenKind;
/// use std::fmt::{self, Display};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum MyTokenKind {
///     Identifier,
///     Number,
///     Plus,
///     Minus,
/// }
///
/// // Implement `Display` so the enum satisfies the `TokenKind` bounds.
/// impl Display for MyTokenKind {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// // MyTokenKind automatically implements `TokenKind` thanks to the blanket impl.
/// fn accepts_kind<T: TokenKind>(_token: T) {}
///
/// accepts_kind(MyTokenKind::Plus); // This works!
/// ```
pub trait TokenKind: Copy + Eq + Hash + Debug + Display {}

/// Blanket implementation: any type that meets the bounds automatically becomes a `TokenKind`.
impl<T> TokenKind for T where T: Copy + Eq + Hash + Debug + Display {}

/// Rich lexer token that carries a kind plus span/lexeme metadata.
///
/// Note: `lexeme` is optional to allow token-stream lexers to be zero-copy by
/// default (recover lexemes from the original input using `span` when needed).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LexToken<K> {
    /// The grammar-facing token kind.
    pub kind: K,
    /// Span of this token in the original input.
    pub span: Span,
    /// Optional raw lexeme text as produced by the lexer.
    ///
    /// When `None`, consumers that need lexeme strings should slice them from
    /// the original input using `span`.
    pub lexeme: Option<String>,
}

impl<K> LexToken<K> {
    /// Create a new lexical token.
    #[must_use]
    pub fn new(kind: K, span: Span, lexeme: impl Into<String>) -> Self {
        Self {
            kind,
            span,
            lexeme: Some(lexeme.into()),
        }
    }

    /// Create a new lexical token without storing a lexeme string.
    ///
    /// Prefer this constructor in token-stream lexers to avoid allocating a
    /// `String` per token in the hot path.
    #[must_use]
    pub const fn new_without_lexeme(kind: K, span: Span) -> Self {
        Self {
            kind,
            span,
            lexeme: None,
        }
    }
}

/// Abstraction over things that can act as parser input tokens.
pub trait TokenLike {
    /// The grammar-facing token kind.
    type Kind: TokenKind;

    /// Return the token kind used for grammar matching.
    fn kind(&self) -> &Self::Kind;

    /// Optional span for diagnostics.
    fn span(&self) -> Option<Span> {
        None
    }

    /// Optional lexeme for diagnostics.
    fn lexeme(&self) -> Option<&str> {
        None
    }
}

impl<K> TokenLike for K
where
    K: TokenKind,
{
    type Kind = K;

    fn kind(&self) -> &Self::Kind {
        self
    }
}

impl<K> TokenLike for LexToken<K>
where
    K: TokenKind,
{
    type Kind = K;

    fn kind(&self) -> &Self::Kind {
        &self.kind
    }

    fn span(&self) -> Option<Span> {
        Some(self.span)
    }

    fn lexeme(&self) -> Option<&str> {
        self.lexeme.as_deref()
    }
}

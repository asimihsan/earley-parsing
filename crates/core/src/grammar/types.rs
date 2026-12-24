// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use serde::{Deserialize, Serialize};
use std::fmt;

/// Identifier for non-terminal symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct NonTerm(pub(crate) usize);

impl NonTerm {
    #[inline]
    pub(crate) const fn new(index: usize) -> Self {
        Self(index)
    }

    #[inline]
    pub(crate) const fn index(self) -> usize {
        self.0
    }
}

impl From<NonTerm> for usize {
    fn from(nt: NonTerm) -> Self {
        nt.0
    }
}

impl fmt::Display for NonTerm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "N{}", self.0)
    }
}

/// Metadata associated with a non-terminal symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct NonTermMeta {
    /// `true` if this non-terminal was generated internally by a `GrammarBuilder`
    /// helper expansion.
    pub is_internal: bool,
}

/// A grammar symbol: either a terminal (produced by the lexer) or a non-terminal.
///
/// `T` is the type that represents terminal kinds (e.g. your lexer's `TokenKind`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Symbol<T> {
    /// Terminal symbol – must match a token of kind `T` at parse time.
    T(T),

    /// Non-terminal symbol – references a production list in the `Grammar`.
    N(NonTerm),
}

/// A production rule `lhs -> rhs`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Production<T> {
    /// Left-hand side (always a non-terminal).
    pub lhs: NonTerm,

    /// Right-hand side: a possibly-empty sequence of symbols.
    pub rhs: Vec<Symbol<T>>,
}

impl<T> Production<T> {
    /// Convenience helper: create a production from any iterable.
    pub fn new<I>(lhs: NonTerm, rhs: I) -> Self
    where
        I: IntoIterator<Item = Symbol<T>>,
    {
        Self {
            lhs,
            rhs: rhs.into_iter().collect(),
        }
    }

    /// `true` if the RHS is empty (`A → ε`).
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.rhs.is_empty()
    }

    /// First symbol, if any.
    #[must_use]
    pub fn first(&self) -> Option<&Symbol<T>> {
        self.rhs.first()
    }

    /// `true` if the first symbol is a terminal.
    #[must_use]
    pub fn starts_with_terminal(&self) -> bool {
        matches!(self.first(), Some(Symbol::T(_)))
    }

    /// `true` if the first symbol is a non-terminal.
    #[must_use]
    pub fn starts_with_nonterminal(&self) -> bool {
        matches!(self.first(), Some(Symbol::N(_)))
    }
}

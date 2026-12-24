// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;

use super::{NonTerm, Symbol};

/// Convert common inputs into a production RHS (`Vec<Symbol<T>>`).
///
/// This is used by [`GrammarBuilder`] helper methods like [`GrammarBuilder::opt`]
/// and [`GrammarBuilder::sep_by0`] so they can accept either:
/// - a single non-terminal (`NonTerm`),
/// - a terminal kind (`&T`),
/// - a single [`Symbol`],
/// - or a small sequence of [`Symbol`]s (e.g. `[Symbol<T>; N]` or `Vec<Symbol<T>>`).
///
/// Most users won't need to name this trait directly.
pub trait IntoRhs<T: TokenKind> {
    /// Convert to a `Vec` of grammar symbols.
    fn into_rhs(self) -> Vec<Symbol<T>>;
}

impl<T: TokenKind> IntoRhs<T> for Symbol<T> {
    fn into_rhs(self) -> Vec<Self> {
        vec![self]
    }
}

impl<T: TokenKind> IntoRhs<T> for NonTerm {
    fn into_rhs(self) -> Vec<Symbol<T>> {
        vec![Symbol::N(self)]
    }
}

impl<T: TokenKind> IntoRhs<T> for &T {
    fn into_rhs(self) -> Vec<Symbol<T>> {
        vec![Symbol::T(*self)]
    }
}

impl<T: TokenKind, const N: usize> IntoRhs<T> for [Symbol<T>; N] {
    fn into_rhs(self) -> Vec<Symbol<T>> {
        self.into_iter().collect()
    }
}

impl<T: TokenKind> IntoRhs<T> for Vec<Symbol<T>> {
    fn into_rhs(self) -> Self {
        self
    }
}

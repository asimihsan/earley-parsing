// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Reusable cohort-construction helpers for text-mode local lexing.

//!
//! Put overlapping token kinds in the same cohort so they compete even when
//! the parser currently expects only one family member.

use earley_parsing_core::TokenKind;

/// Build a keyword-vs-identifier cohort with deterministic ordering.
///
/// The returned cohort always starts with `ident` and then includes `keywords`
/// in first-seen order, skipping duplicates.
///
/// # Example (query keywords)
/// ```rust
/// use earley_parsing_helpers::local_lexing::keyword_ident_cohort;
/// use std::fmt;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok { Ident, Select, Where }
///
/// impl fmt::Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let cohort = keyword_ident_cohort(Tok::Ident, [Tok::Select, Tok::Where]);
/// assert_eq!(cohort, vec![Tok::Ident, Tok::Select, Tok::Where]);
/// ```
#[must_use]
pub fn keyword_ident_cohort<K>(ident: K, keywords: impl IntoIterator<Item = K>) -> Vec<K>
where
    K: TokenKind,
{
    let mut cohort: Vec<K> = vec![ident];
    for keyword in keywords {
        if !cohort.contains(&keyword) {
            cohort.push(keyword);
        }
    }
    cohort
}

/// Build an operator-family cohort with deterministic ordering.
///
/// This is useful for competing token families such as `=`, `==`, `===`.
/// Duplicates are removed while preserving first-seen order.
///
/// # Example (Pkl-like)
/// ```rust
/// use earley_parsing_helpers::local_lexing::operator_family_cohort;
/// use std::fmt;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok { Eq, EqEq, EqEqEq }
///
/// impl fmt::Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let cohort = operator_family_cohort([Tok::Eq, Tok::EqEq, Tok::EqEqEq, Tok::EqEq]);
/// assert_eq!(cohort, vec![Tok::Eq, Tok::EqEq, Tok::EqEqEq]);
/// ```
#[must_use]
pub fn operator_family_cohort<K>(operators: impl IntoIterator<Item = K>) -> Vec<K>
where
    K: TokenKind,
{
    let mut cohort: Vec<K> = Vec::new();
    for operator in operators {
        if !cohort.contains(&operator) {
            cohort.push(operator);
        }
    }
    cohort
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{keyword_ident_cohort, operator_family_cohort};
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        Ident,
        IfKw,
        LetKw,
        Eq,
        EqEq,
        EqEqEq,
    }

    impl fmt::Display for Tok {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{self:?}")
        }
    }

    #[test]
    fn keyword_ident_cohort_puts_ident_first_and_deduplicates() {
        let cohort = keyword_ident_cohort(Tok::Ident, [Tok::IfKw, Tok::LetKw, Tok::IfKw]);
        assert_eq!(cohort, vec![Tok::Ident, Tok::IfKw, Tok::LetKw]);
    }

    #[test]
    fn operator_family_cohort_deduplicates_preserving_order() {
        let cohort = operator_family_cohort([Tok::Eq, Tok::EqEq, Tok::EqEqEq, Tok::EqEq]);
        assert_eq!(cohort, vec![Tok::Eq, Tok::EqEq, Tok::EqEqEq]);
    }
}

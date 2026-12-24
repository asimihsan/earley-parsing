// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;
use crate::hasher::{HashMap, HashSet};
use std::panic::Location;
use thiserror::Error;

use super::{Grammar, NonTerm, NonTermMeta, Production, Symbol};

mod expr_fragments;
mod fragments;
mod helpers;

pub use expr_fragments::{
    BinOpParts, ExprLadderBuilder, ExprLadderParts, PostfixChainParts, PrefixUnaryParts,
};
pub use fragments::{
    DelimitedSepBy0Parts, DelimitedSepBy1Parts, ObjectMembersParts, TerminatorMode,
    TerminatorSetParts,
};
pub use helpers::SepBy0Parts;

/// Errors that can occur while building a [`Grammar`] from a [`GrammarBuilder`].
#[derive(Debug, Error)]
pub enum GrammarBuildError {
    /// A production referenced a non-terminal that was never declared.
    #[error("unknown non-terminal referenced: {name} at {at}")]
    UnknownNonTerm {
        /// The raw non-terminal id for debugging.
        nt: NonTerm,
        /// Display-friendly name, including the id if known.
        name: String,
        /// Caller location where the production was added.
        at: &'static Location<'static>,
    },

    /// The start symbol has no productions.
    #[error("start symbol has no productions: {name} at {at}")]
    MissingStartProductions {
        /// The raw non-terminal id for debugging.
        nt: NonTerm,
        /// Display-friendly name, including the id if known.
        name: String,
        /// Caller location where the grammar was built.
        at: &'static Location<'static>,
    },
}

/// Errors that can occur while using [`GrammarBuilder`], independent of `build()`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum GrammarBuilderError {
    /// Non-terminal names starting with `$` are reserved for helper-generated symbols.
    #[error(
        "invalid non-terminal name {name:?}: names starting with '$' are reserved for helper expansions"
    )]
    ReservedNonTermName {
        /// The invalid user-provided name.
        name: String,
    },
}

/// Ergonomic builder for grammars with named non-terminals.
///
/// # Example
/// ```rust
/// use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
/// use earley_parsing_core::TokenKind;
/// use std::fmt::{self, Display};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok {
///     Id,
///     Plus,
/// }
///
/// impl Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let mut builder = GrammarBuilder::new("Expr").unwrap();
/// let expr = builder.start();
/// let term = builder.nt("Term").unwrap();
///
/// builder
///     .rule(expr)
///     .rhs([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(term)])
///     .alt([Symbol::N(term)]);
///
/// builder.rule(term).rhs([Symbol::T(Tok::Id)]);
///
/// let grammar = builder.build().unwrap();
/// assert_eq!(grammar.pretty_nt(expr), "Expr");
/// ```
///
/// # Helper patterns
/// `GrammarBuilder` also provides small helpers for common EBNF patterns like
/// optional symbols and separated lists:
///
/// Note: non-terminal names beginning with `$` are reserved for helper-generated
/// internal symbols. User code must not call `nt("$...")`.
///
/// ```rust
/// use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
/// use earley_parsing_core::TokenKind;
/// use std::fmt::{self, Display};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok {
///     Id,
///     Comma,
/// }
///
/// impl Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let mut builder = GrammarBuilder::new("List").unwrap();
/// let list = builder.start();
/// let item = builder.nt("Item").unwrap();
///
/// builder.rule(item).rhs([Symbol::T(Tok::Id)]);
/// builder.sep_by0(list, item, &Tok::Comma);
///
/// let grammar = builder.build().unwrap();
/// assert!(grammar.prods_by_lhs.contains_key(&list));
/// ```
#[derive(Debug, Clone)]
pub struct GrammarBuilder<T: TokenKind> {
    start: NonTerm,
    names: Vec<String>,
    name_to_nt: HashMap<String, NonTerm>,
    nonterm_meta: Vec<NonTermMeta>,
    next_internal_id: usize,
    productions: Vec<Production<T>>,
    production_sites: Vec<&'static Location<'static>>,
}

impl<T: TokenKind> GrammarBuilder<T> {
    /// Create a new builder with the given start symbol name.
    ///
    /// # Errors
    /// Returns [`GrammarBuilderError::ReservedNonTermName`] if `start_name` begins
    /// with `$` (reserved for helper-generated internal symbols).
    pub fn new(start_name: impl Into<String>) -> Result<Self, GrammarBuilderError> {
        let mut builder = Self {
            start: NonTerm::new(0),
            names: Vec::new(),
            name_to_nt: HashMap::default(),
            nonterm_meta: Vec::new(),
            next_internal_id: 0,
            productions: Vec::new(),
            production_sites: Vec::new(),
        };
        let start = builder.nt(start_name)?;
        builder.start = start;
        Ok(builder)
    }

    /// Return the start non-terminal.
    #[must_use]
    pub const fn start(&self) -> NonTerm {
        self.start
    }

    /// Declare (or retrieve) a non-terminal by name.
    ///
    /// # Errors
    /// Returns [`GrammarBuilderError::ReservedNonTermName`] if `name` begins with
    /// `$` (reserved for helper-generated internal symbols).
    pub fn nt(&mut self, name: impl Into<String>) -> Result<NonTerm, GrammarBuilderError> {
        let name = name.into();
        if name.starts_with('$') {
            return Err(GrammarBuilderError::ReservedNonTermName { name });
        }
        if let Some(nt) = self.name_to_nt.get(&name) {
            return Ok(*nt);
        }
        let nt = NonTerm::new(self.names.len());
        self.names.push(name.clone());
        self.name_to_nt.insert(name, nt);
        self.nonterm_meta.push(NonTermMeta::default());
        Ok(nt)
    }

    /// Declare a helper-generated **internal** non-terminal.
    ///
    /// This is an "advanced" API intended for writing reusable grammar-fragment helpers
    /// outside `earley-parsing-core` while preserving CST ergonomics.
    ///
    /// Internal non-terminals:
    /// - are named using a reserved `$...` scheme (names are not part of the public API),
    /// - are marked with [`crate::grammar::NonTermMeta::is_internal`],
    /// - are hidden by default in CST output (see [`crate::cst::CstOptions::include_internal`]).
    ///
    /// `hint` is used only to make internal names more readable in debugging output
    /// (it is sanitized and disambiguated with an internal counter).
    #[must_use]
    pub fn internal_nt(&mut self, hint: &str) -> NonTerm {
        let id = self.next_internal_id;
        self.next_internal_id += 1;

        let hint = sanitize_internal_hint(hint);
        let name = if hint.is_empty() {
            format!("$internal_{id}")
        } else {
            format!("${hint}_{id}")
        };
        if let Some(nt) = self.name_to_nt.get(&name) {
            return *nt;
        }

        let nt = NonTerm::new(self.names.len());
        self.names.push(name.clone());
        self.name_to_nt.insert(name, nt);
        self.nonterm_meta.push(NonTermMeta { is_internal: true });
        nt
    }

    /// Helper to construct a terminal symbol.
    #[must_use]
    pub const fn t(&self, kind: T) -> Symbol<T> {
        Symbol::T(kind)
    }

    /// Begin a rule definition for the given LHS.
    #[must_use]
    #[track_caller]
    pub const fn rule(&mut self, lhs: NonTerm) -> RuleBuilder<'_, T> {
        RuleBuilder { builder: self, lhs }
    }

    fn pretty_nt_name(&self, nt: NonTerm) -> String {
        self.names
            .get(nt.index())
            .map_or_else(|| format!("{nt}"), |name| format!("{name} ({nt})"))
    }

    /// Finalize the grammar, validating invariants.
    ///
    /// # Errors
    /// Returns [`GrammarBuildError`] if the grammar references an unknown
    /// non-terminal or if the start symbol has no productions.
    #[track_caller]
    pub fn build(self) -> Result<Grammar<T>, GrammarBuildError> {
        let mut known = HashSet::default();
        known.extend(self.name_to_nt.values().copied());

        for (idx, prod) in self.productions.iter().enumerate() {
            let at = self
                .production_sites
                .get(idx)
                .copied()
                .unwrap_or_else(Location::caller);
            if !known.contains(&prod.lhs) {
                return Err(GrammarBuildError::UnknownNonTerm {
                    nt: prod.lhs,
                    name: self.pretty_nt_name(prod.lhs),
                    at,
                });
            }
            for sym in &prod.rhs {
                if let Symbol::N(nt) = sym
                    && !known.contains(nt)
                {
                    return Err(GrammarBuildError::UnknownNonTerm {
                        nt: *nt,
                        name: self.pretty_nt_name(*nt),
                        at,
                    });
                }
            }
        }

        if !self.productions.iter().any(|p| p.lhs == self.start) {
            return Err(GrammarBuildError::MissingStartProductions {
                nt: self.start,
                name: self.pretty_nt_name(self.start),
                at: Location::caller(),
            });
        }

        Ok(Grammar::with_names_and_meta(
            self.start,
            self.productions,
            self.names,
            self.nonterm_meta,
        ))
    }
}

fn sanitize_internal_hint(hint: &str) -> String {
    let mut out = String::with_capacity(hint.len());
    let mut prev_underscore = false;
    for ch in hint.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_underscore = false;
            continue;
        }

        if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }

    out.trim_matches('_').to_string()
}

/// Fluent rule builder for [`GrammarBuilder`].
#[derive(Debug)]
pub struct RuleBuilder<'a, T: TokenKind> {
    builder: &'a mut GrammarBuilder<T>,
    lhs: NonTerm,
}

impl<T: TokenKind> RuleBuilder<'_, T> {
    /// Add a production alternative for the current LHS.
    #[track_caller]
    #[allow(clippy::return_self_not_must_use)]
    pub fn rhs<I>(self, rhs: I) -> Self
    where
        I: IntoIterator<Item = Symbol<T>>,
    {
        self.push_rhs(rhs, Location::caller())
    }

    /// Alias for [`RuleBuilder::rhs`] to express alternatives fluently.
    #[track_caller]
    #[allow(clippy::return_self_not_must_use)]
    pub fn alt<I>(self, rhs: I) -> Self
    where
        I: IntoIterator<Item = Symbol<T>>,
    {
        self.push_rhs(rhs, Location::caller())
    }

    fn push_rhs<I>(self, rhs: I, at: &'static Location<'static>) -> Self
    where
        I: IntoIterator<Item = Symbol<T>>,
    {
        let prod = Production::new(self.lhs, rhs);
        self.builder.productions.push(prod);
        self.builder.production_sites.push(at);
        self
    }
}

#[cfg(test)]
mod fragments_tests;

#[cfg(test)]
mod fragments_cst_tests;

#[cfg(test)]
mod fragments_sep_by1_tests;

#[cfg(test)]
mod expr_fragments_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::Tok;

    #[test]
    fn build_error_includes_location_for_unknown_nonterm() {
        let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
        let s = builder.start();
        let unknown = NonTerm::new(9);
        let line = line!() + 1;
        builder.rule(s).rhs([Symbol::N(unknown)]);
        let err = builder.build().unwrap_err();
        let msg = err.to_string();
        let expected_loc = format!("{}:{}", file!(), line);
        assert!(
            msg.contains(&expected_loc),
            "expected location {expected_loc} in error, got: {msg}"
        );
        assert!(msg.contains("unknown non-terminal"));
        assert!(msg.contains("N9"));
    }

    #[test]
    fn build_error_includes_start_name_and_location() {
        let builder = GrammarBuilder::<Tok>::new("Start").unwrap();
        let line = line!() + 1;
        let err = builder.build().unwrap_err();
        let msg = err.to_string();
        let expected_loc = format!("{}:{}", file!(), line);
        assert!(
            msg.contains(&expected_loc),
            "expected location {expected_loc} in error, got: {msg}"
        );
        assert!(msg.contains("start symbol has no productions"));
        assert!(msg.contains("Start (N0)"));
    }

    #[test]
    fn nt_rejects_reserved_internal_prefix() {
        let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
        let err = builder.nt("$nope").unwrap_err();
        assert!(matches!(
            err,
            GrammarBuilderError::ReservedNonTermName { .. }
        ));
        assert!(err.to_string().contains("reserved"));
    }
}

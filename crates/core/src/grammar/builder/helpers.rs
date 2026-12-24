// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use std::panic::Location;

use crate::TokenKind;

use super::super::{IntoRhs, NonTerm, Production, Symbol};
use super::GrammarBuilder;

/// Internal helper parts returned by [`GrammarBuilder::sep_by0_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SepBy0Parts {
    /// The helper-generated, non-empty list symbol.
    pub nonempty: NonTerm,
}

impl<T: TokenKind> GrammarBuilder<T> {
    /// Emit `L -> ε | X`.
    #[track_caller]
    pub fn opt<X>(&mut self, lhs: NonTerm, rhs: X) -> &mut Self
    where
        X: IntoRhs<T>,
    {
        let at = Location::caller();
        self.productions.push(Production::new(lhs, []));
        self.production_sites.push(at);
        self.productions.push(Production::new(lhs, rhs.into_rhs()));
        self.production_sites.push(at);
        self
    }

    /// Emit `L -> ε | L X`.
    #[track_caller]
    pub fn rep0<X>(&mut self, lhs: NonTerm, rhs: X) -> &mut Self
    where
        X: IntoRhs<T>,
    {
        let at = Location::caller();
        let rhs = rhs.into_rhs();
        let mut recursive = Vec::with_capacity(rhs.len() + 1);
        recursive.push(Symbol::N(lhs));
        recursive.extend(rhs);

        self.productions.push(Production::new(lhs, []));
        self.production_sites.push(at);
        self.productions.push(Production::new(lhs, recursive));
        self.production_sites.push(at);
        self
    }

    /// Emit `L -> X | L X`.
    #[track_caller]
    pub fn rep1<X>(&mut self, lhs: NonTerm, rhs: X) -> &mut Self
    where
        X: IntoRhs<T>,
    {
        let at = Location::caller();
        let rhs = rhs.into_rhs();
        let mut recursive = Vec::with_capacity(rhs.len() + 1);
        recursive.push(Symbol::N(lhs));
        recursive.extend(rhs.iter().cloned());

        self.productions.push(Production::new(lhs, rhs));
        self.production_sites.push(at);
        self.productions.push(Production::new(lhs, recursive));
        self.production_sites.push(at);
        self
    }

    /// Emit `L -> X | L Sep X`.
    #[track_caller]
    pub fn sep_by1<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> &mut Self
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let at = Location::caller();
        let item = item.into_rhs();
        let sep = sep.into_rhs();
        let mut recursive = Vec::with_capacity(1 + sep.len() + item.len());
        recursive.push(Symbol::N(lhs));
        recursive.extend(sep.iter().cloned());
        recursive.extend(item.iter().cloned());

        self.productions.push(Production::new(lhs, item));
        self.production_sites.push(at);
        self.productions.push(Production::new(lhs, recursive));
        self.production_sites.push(at);
        self
    }

    /// Emit a correct `sep_by0` expansion using an internal non-empty list symbol.
    ///
    /// This avoids the classic nullable-left-recursive bug where `L -> ε | L Sep Item`
    /// would admit leading separators (`L => ε Sep Item`).
    ///
    /// Expansion shape:
    /// - `L -> ε | NonEmpty`
    /// - `NonEmpty -> Item | NonEmpty Sep Item`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[track_caller]
    pub fn sep_by0_parts<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> SepBy0Parts
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let at = Location::caller();
        let item = item.into_rhs();
        let sep = sep.into_rhs();

        let lhs_name = self.names.get(lhs.index()).map_or("list", String::as_str);
        let nonempty = self.internal_nt(&format!("sep_by0_nonempty_{lhs_name}"));

        // L -> ε
        self.productions.push(Production::new(lhs, []));
        self.production_sites.push(at);

        // L -> NonEmpty
        self.productions
            .push(Production::new(lhs, [Symbol::N(nonempty)]));
        self.production_sites.push(at);

        // NonEmpty -> Item
        self.productions
            .push(Production::new(nonempty, item.clone()));
        self.production_sites.push(at);

        // NonEmpty -> NonEmpty Sep Item
        let mut recursive = Vec::with_capacity(1 + sep.len() + item.len());
        recursive.push(Symbol::N(nonempty));
        recursive.extend(sep.iter().cloned());
        recursive.extend(item.iter().cloned());
        self.productions.push(Production::new(nonempty, recursive));
        self.production_sites.push(at);

        SepBy0Parts { nonempty }
    }

    /// Emit a correct `sep_by0` expansion that also permits an optional trailing
    /// separator.
    ///
    /// This keeps the same “no leading separators” property as [`sep_by0_parts`],
    /// while accepting:
    /// - `Item Sep` (single-item list with trailing separator)
    /// - `Item (Sep Item)* Sep` (multi-item list with trailing separator)
    ///
    /// Expansion shape:
    /// - `L -> ε | NonEmpty | NonEmpty Sep`
    /// - `NonEmpty -> Item | NonEmpty Sep Item`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[track_caller]
    pub fn sep_by0_trailing_parts<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> SepBy0Parts
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let at = Location::caller();
        let item = item.into_rhs();
        let sep = sep.into_rhs();

        let lhs_name = self.names.get(lhs.index()).map_or("list", String::as_str);
        let nonempty = self.internal_nt(&format!("sep_by0_trailing_nonempty_{lhs_name}"));

        // L -> ε
        self.productions.push(Production::new(lhs, []));
        self.production_sites.push(at);

        // L -> NonEmpty
        self.productions
            .push(Production::new(lhs, [Symbol::N(nonempty)]));
        self.production_sites.push(at);

        // L -> NonEmpty Sep
        let mut trailing = Vec::with_capacity(1 + sep.len());
        trailing.push(Symbol::N(nonempty));
        trailing.extend(sep.iter().cloned());
        self.productions.push(Production::new(lhs, trailing));
        self.production_sites.push(at);

        // NonEmpty -> Item
        self.productions
            .push(Production::new(nonempty, item.clone()));
        self.production_sites.push(at);

        // NonEmpty -> NonEmpty Sep Item
        let mut recursive = Vec::with_capacity(1 + sep.len() + item.len());
        recursive.push(Symbol::N(nonempty));
        recursive.extend(sep.iter().cloned());
        recursive.extend(item.iter().cloned());
        self.productions.push(Production::new(nonempty, recursive));
        self.production_sites.push(at);

        SepBy0Parts { nonempty }
    }

    /// Emit a correct `sep_by1` expansion that also permits an optional trailing
    /// separator.
    ///
    /// This accepts:
    /// - `Item` (single-item list)
    /// - `Item (Sep Item)*` (multi-item list)
    /// - optionally with a single trailing separator: `... Sep`
    ///
    /// Expansion shape:
    /// - `L -> NonEmpty | NonEmpty Sep`
    /// - `NonEmpty -> Item | NonEmpty Sep Item`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[track_caller]
    pub fn sep_by1_trailing_parts<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> SepBy0Parts
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let at = Location::caller();
        let item = item.into_rhs();
        let sep = sep.into_rhs();

        let lhs_name = self.names.get(lhs.index()).map_or("list", String::as_str);
        let nonempty = self.internal_nt(&format!("sep_by1_trailing_nonempty_{lhs_name}"));

        // L -> NonEmpty
        self.productions
            .push(Production::new(lhs, [Symbol::N(nonempty)]));
        self.production_sites.push(at);

        // L -> NonEmpty Sep
        let mut trailing = Vec::with_capacity(1 + sep.len());
        trailing.push(Symbol::N(nonempty));
        trailing.extend(sep.iter().cloned());
        self.productions.push(Production::new(lhs, trailing));
        self.production_sites.push(at);

        // NonEmpty -> Item
        self.productions
            .push(Production::new(nonempty, item.clone()));
        self.production_sites.push(at);

        // NonEmpty -> NonEmpty Sep Item
        let mut recursive = Vec::with_capacity(1 + sep.len() + item.len());
        recursive.push(Symbol::N(nonempty));
        recursive.extend(sep.iter().cloned());
        recursive.extend(item.iter().cloned());
        self.productions.push(Production::new(nonempty, recursive));
        self.production_sites.push(at);

        SepBy0Parts { nonempty }
    }

    /// Emit a correct `sep_by0` expansion.
    #[track_caller]
    pub fn sep_by0<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> &mut Self
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let _parts = self.sep_by0_parts(lhs, item, sep);
        self
    }

    /// Emit a correct `sep_by0` expansion that also permits an optional trailing separator.
    #[track_caller]
    pub fn sep_by0_trailing<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> &mut Self
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let _parts = self.sep_by0_trailing_parts(lhs, item, sep);
        self
    }

    /// Emit a correct `sep_by1` expansion that also permits an optional trailing separator.
    #[track_caller]
    pub fn sep_by1_trailing<X, Sep>(&mut self, lhs: NonTerm, item: X, sep: Sep) -> &mut Self
    where
        X: IntoRhs<T>,
        Sep: IntoRhs<T>,
    {
        let _parts = self.sep_by1_trailing_parts(lhs, item, sep);
        self
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use crate::ParseOptions;
    use crate::Parser;
    use crate::grammar::{Grammar, Symbol};
    use crate::test_util::Tok;

    fn rhs_lists(grammar: &Grammar<Tok>, lhs: NonTerm) -> Vec<Vec<Symbol<Tok>>> {
        grammar
            .prod_ids_of(lhs)
            .unwrap_or_default()
            .iter()
            .map(|&idx| grammar.productions[idx].rhs.clone())
            .collect()
    }

    #[test]
    fn builder_helpers_opt_emits_expected_productions() {
        let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
        let s = builder.start();
        builder.opt(s, &Tok::A);
        let grammar = builder.build().unwrap();
        assert_eq!(
            rhs_lists(&grammar, s),
            vec![vec![], vec![Symbol::T(Tok::A)]]
        );
    }

    #[test]
    fn builder_helpers_rep0_emits_expected_productions() {
        let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
        let s = builder.start();
        builder.rep0(s, &Tok::A);
        let grammar = builder.build().unwrap();
        assert_eq!(
            rhs_lists(&grammar, s),
            vec![vec![], vec![Symbol::N(s), Symbol::T(Tok::A)]]
        );
    }

    #[test]
    fn builder_helpers_rep1_emits_expected_productions() {
        let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
        let s = builder.start();
        builder.rep1(s, &Tok::A);
        let grammar = builder.build().unwrap();
        assert_eq!(
            rhs_lists(&grammar, s),
            vec![
                vec![Symbol::T(Tok::A)],
                vec![Symbol::N(s), Symbol::T(Tok::A)]
            ]
        );
    }

    #[test]
    fn builder_helpers_sep_by1_emits_expected_productions() {
        let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
        let list = builder.start();
        let item = builder.nt("Item").unwrap();
        builder.rule(item).rhs([Symbol::T(Tok::A)]);
        builder.sep_by1(list, item, &Tok::B);
        let grammar = builder.build().unwrap();
        assert_eq!(
            rhs_lists(&grammar, list),
            vec![
                vec![Symbol::N(item)],
                vec![Symbol::N(list), Symbol::T(Tok::B), Symbol::N(item)]
            ]
        );
    }

    #[test]
    fn builder_helpers_sep_by0_parts_emits_expected_productions() {
        let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
        let list = builder.start();
        let item = builder.nt("Item").unwrap();
        builder.rule(item).rhs([Symbol::T(Tok::A)]);

        let parts = builder.sep_by0_parts(list, item, &Tok::B);

        let grammar = builder.build().unwrap();
        assert_eq!(
            rhs_lists(&grammar, list),
            vec![vec![], vec![Symbol::N(parts.nonempty)]]
        );
        assert_eq!(
            rhs_lists(&grammar, parts.nonempty),
            vec![
                vec![Symbol::N(item)],
                vec![
                    Symbol::N(parts.nonempty),
                    Symbol::T(Tok::B),
                    Symbol::N(item)
                ]
            ]
        );
    }

    #[test]
    fn sep_by0_behavior_rejects_leading_separator() {
        let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
        let list = builder.start();
        let item = builder.nt("Item").unwrap();

        builder.rule(item).rhs([Symbol::T(Tok::A)]);
        builder.sep_by0(list, item, &Tok::B);

        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);

        let ok_empty: [Tok; 0] = [];
        assert!(parser.parse(&ok_empty, ParseOptions::default()).accepted);

        let ok_one = [Tok::A];
        assert!(parser.parse(&ok_one, ParseOptions::default()).accepted);

        let ok_two = [Tok::A, Tok::B, Tok::A];
        assert!(parser.parse(&ok_two, ParseOptions::default()).accepted);

        let bad_leading = [Tok::B, Tok::A];
        assert!(!parser.parse(&bad_leading, ParseOptions::default()).accepted);
    }
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Non-empty list fragments (`sep_by1*`) that build on [`GrammarBuilder`] helpers.

use std::panic::Location;

use bon::bon;

use crate::TokenKind;

use super::{DelimitedSepBy0Args, GrammarBuilder, ObjectMembersParts};
use crate::grammar::{IntoRhs, NonTerm, Production, Symbol};

/// Internal helper parts returned by [`GrammarBuilder::delimited_sep_by1_trailing_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelimitedSepBy1Parts {
    /// The helper-generated `Items` symbol from:
    /// - `List -> Open Items Close`
    ///
    /// This symbol is generated via `internal_nt(...)` and is hidden by default
    /// in CST output.
    pub items: NonTerm,

    /// The helper-generated, non-empty list symbol underlying `items`'s list
    /// expansion.
    pub nonempty: NonTerm,
}

#[bon]
impl<T: TokenKind> GrammarBuilder<T> {
    fn delimited_sep_by1_trailing_parts_impl(
        &mut self,
        at: &'static Location<'static>,
        lhs: NonTerm,
        args: DelimitedSepBy0Args<T>,
    ) -> DelimitedSepBy1Parts {
        let lhs_name = self.names.get(lhs.index()).map_or("list", String::as_str);
        let items = self.internal_nt(&format!("delimited_items_{lhs_name}"));

        let mut rhs = Vec::with_capacity(args.open.len() + 1 + args.close.len());
        rhs.extend(args.open);
        rhs.push(Symbol::N(items));
        rhs.extend(args.close);
        self.productions.push(Production::new(lhs, rhs));
        self.production_sites.push(at);

        let parts = self.sep_by1_trailing_parts(items, args.item, args.sep);
        DelimitedSepBy1Parts {
            items,
            nonempty: parts.nonempty,
        }
    }

    /// Define a delimited, non-empty separated list that also permits an
    /// optional trailing separator:
    /// - `List -> Open Items Close`
    /// - `Items -> Item (Sep Item)* | Item (Sep Item)* Sep`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn delimited_sep_by1_trailing_parts(
        &mut self,
        #[builder(start_fn)] lhs: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] open: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] sep: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] close: Vec<Symbol<T>>,
    ) -> DelimitedSepBy1Parts {
        let at = Location::caller();
        self.delimited_sep_by1_trailing_parts_impl(
            at,
            lhs,
            DelimitedSepBy0Args {
                open,
                item,
                sep,
                close,
            },
        )
    }

    /// Convenience wrapper for [`GrammarBuilder::delimited_sep_by1_trailing_parts`].
    #[builder(finish_fn = emit)]
    #[track_caller]
    pub fn delimited_sep_by1_trailing(
        &mut self,
        #[builder(start_fn)] lhs: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] open: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] sep: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] close: Vec<Symbol<T>>,
    ) -> &mut Self {
        let at = Location::caller();
        let _parts = self.delimited_sep_by1_trailing_parts_impl(
            at,
            lhs,
            DelimitedSepBy0Args {
                open,
                item,
                sep,
                close,
            },
        );
        self
    }

    /// Define an object-like, non-empty member list that permits an optional
    /// trailing comma:
    /// - `Object -> LBrace Members RBrace`
    /// - `Members -> Pair (Comma Pair)* | Pair (Comma Pair)* Comma`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn object_members_sep_by1_trailing_parts(
        &mut self,
        #[builder(start_fn)] object: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] lbrace: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] pair: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] comma: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] rbrace: Vec<Symbol<T>>,
    ) -> ObjectMembersParts {
        let at = Location::caller();
        let parts = self.delimited_sep_by1_trailing_parts_impl(
            at,
            object,
            DelimitedSepBy0Args {
                open: lbrace,
                item: pair,
                sep: comma,
                close: rbrace,
            },
        );
        ObjectMembersParts {
            members: parts.items,
            nonempty: parts.nonempty,
        }
    }

    /// Convenience wrapper for [`GrammarBuilder::object_members_sep_by1_trailing_parts`].
    #[builder(finish_fn = emit)]
    #[track_caller]
    pub fn object_members_sep_by1_trailing(
        &mut self,
        #[builder(start_fn)] object: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] lbrace: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] pair: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] comma: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] rbrace: Vec<Symbol<T>>,
    ) -> &mut Self {
        let at = Location::caller();
        let _parts = self.delimited_sep_by1_trailing_parts_impl(
            at,
            object,
            DelimitedSepBy0Args {
                open: lbrace,
                item: pair,
                sep: comma,
                close: rbrace,
            },
        );
        self
    }
}

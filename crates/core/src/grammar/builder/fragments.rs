// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Higher-level grammar fragment helpers.
//!
//! These helpers build on the lower-level EBNF helpers (`opt`, `rep*`, `sep_by*`)
//! to encode “language-shaped” patterns that show up repeatedly in real grammars:
//! delimited lists, object/member lists, and statement terminators.

use std::panic::Location;

use bon::bon;

use crate::TokenKind;

use super::super::{IntoRhs, NonTerm, Production, Symbol};
use super::GrammarBuilder;

mod sep_by1;

pub use sep_by1::DelimitedSepBy1Parts;

/// Internal helper parts returned by [`GrammarBuilder::delimited_sep_by0_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelimitedSepBy0Parts {
    /// The helper-generated `Items` symbol from:
    /// - `List -> Open Items Close`
    ///
    /// This symbol is generated via `internal_nt(...)` and is hidden by default
    /// in CST output.
    pub items: NonTerm,

    /// The helper-generated, non-empty list symbol underlying `items`'s `sep_by0`
    /// expansion.
    pub nonempty: NonTerm,
}

#[derive(Debug, Clone)]
struct DelimitedSepBy0Args<T: TokenKind> {
    open: Vec<Symbol<T>>,
    item: Vec<Symbol<T>>,
    sep: Vec<Symbol<T>>,
    close: Vec<Symbol<T>>,
}

/// Internal helper parts returned by [`GrammarBuilder::object_members_sep_by0_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectMembersParts {
    /// The helper-generated `Members` symbol from:
    /// - `Object -> LBrace Members RBrace`
    pub members: NonTerm,

    /// The helper-generated, non-empty list symbol underlying `members`'s `sep_by0`
    /// expansion.
    pub nonempty: NonTerm,
}

/// Modes for statement termination with a terminator token set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminatorMode {
    /// Exactly one terminator token is required.
    RequiredOne,
    /// A terminator token is optional (`0` or `1`).
    Optional,
    /// One-or-more terminator tokens are required (`+`).
    OneOrMore,
}

/// Internal helper parts returned by [`GrammarBuilder::terminated_by_set_parts`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminatorSetParts {
    /// The helper-generated `Terminator` symbol with alternatives for the set.
    pub terminator: NonTerm,
    /// The helper-generated `Terminators1` symbol for [`TerminatorMode::OneOrMore`].
    pub terminators1: Option<NonTerm>,
}

#[bon]
impl<T: TokenKind> GrammarBuilder<T> {
    fn delimited_sep_by0_parts_impl(
        &mut self,
        at: &'static Location<'static>,
        lhs: NonTerm,
        args: DelimitedSepBy0Args<T>,
    ) -> DelimitedSepBy0Parts {
        let lhs_name = self.names.get(lhs.index()).map_or("list", String::as_str);
        let items = self.internal_nt(&format!("delimited_items_{lhs_name}"));

        let mut rhs = Vec::with_capacity(args.open.len() + 1 + args.close.len());
        rhs.extend(args.open);
        rhs.push(Symbol::N(items));
        rhs.extend(args.close);
        self.productions.push(Production::new(lhs, rhs));
        self.production_sites.push(at);

        let parts = self.sep_by0_parts(items, args.item, args.sep);
        DelimitedSepBy0Parts {
            items,
            nonempty: parts.nonempty,
        }
    }

    fn delimited_sep_by0_trailing_parts_impl(
        &mut self,
        at: &'static Location<'static>,
        lhs: NonTerm,
        args: DelimitedSepBy0Args<T>,
    ) -> DelimitedSepBy0Parts {
        let lhs_name = self.names.get(lhs.index()).map_or("list", String::as_str);
        let items = self.internal_nt(&format!("delimited_items_{lhs_name}"));

        let mut rhs = Vec::with_capacity(args.open.len() + 1 + args.close.len());
        rhs.extend(args.open);
        rhs.push(Symbol::N(items));
        rhs.extend(args.close);
        self.productions.push(Production::new(lhs, rhs));
        self.production_sites.push(at);

        let parts = self.sep_by0_trailing_parts(items, args.item, args.sep);
        DelimitedSepBy0Parts {
            items,
            nonempty: parts.nonempty,
        }
    }

    /// Define a delimited, optionally-empty separated list:
    /// - `List -> Open Items Close`
    /// - `Items -> ε | Item (Sep Item)*`
    ///
    /// This helper allocates internal helper symbols automatically and relies on
    /// a correct `sep_by0_parts` expansion to avoid admitting leading separators.
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn delimited_sep_by0_parts(
        &mut self,
        #[builder(start_fn)] lhs: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] open: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] sep: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] close: Vec<Symbol<T>>,
    ) -> DelimitedSepBy0Parts {
        let at = Location::caller();
        self.delimited_sep_by0_parts_impl(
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

    /// Convenience wrapper for [`GrammarBuilder::delimited_sep_by0_parts`].
    #[builder(finish_fn = emit)]
    #[track_caller]
    pub fn delimited_sep_by0(
        &mut self,
        #[builder(start_fn)] lhs: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] open: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] sep: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] close: Vec<Symbol<T>>,
    ) -> &mut Self {
        let at = Location::caller();
        let _parts = self.delimited_sep_by0_parts_impl(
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

    /// Define a delimited, optionally-empty separated list that also permits an
    /// optional trailing separator:
    /// - `List -> Open Items Close`
    /// - `Items -> ε | Item (Sep Item)* | Item (Sep Item)* Sep`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn delimited_sep_by0_trailing_parts(
        &mut self,
        #[builder(start_fn)] lhs: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] open: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] sep: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] close: Vec<Symbol<T>>,
    ) -> DelimitedSepBy0Parts {
        let at = Location::caller();
        self.delimited_sep_by0_trailing_parts_impl(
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

    /// Convenience wrapper for [`GrammarBuilder::delimited_sep_by0_trailing_parts`].
    #[builder(finish_fn = emit)]
    #[track_caller]
    pub fn delimited_sep_by0_trailing(
        &mut self,
        #[builder(start_fn)] lhs: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] open: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] sep: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] close: Vec<Symbol<T>>,
    ) -> &mut Self {
        let at = Location::caller();
        let _parts = self.delimited_sep_by0_trailing_parts_impl(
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

    /// Define an object-like member list:
    /// - `Object -> LBrace Members RBrace`
    /// - `Members -> ε | Pair (Comma Pair)*`
    ///
    /// The caller can supply `pair` as either:
    /// - a `Pair` non-terminal, or
    /// - an inline RHS fragment like `[Key, Colon, Value]`.
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn object_members_sep_by0_parts(
        &mut self,
        #[builder(start_fn)] object: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] lbrace: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] pair: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] comma: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] rbrace: Vec<Symbol<T>>,
    ) -> ObjectMembersParts {
        let at = Location::caller();
        let parts = self.delimited_sep_by0_parts_impl(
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

    /// Convenience wrapper for [`GrammarBuilder::object_members_sep_by0_parts`].
    #[builder(finish_fn = emit)]
    #[track_caller]
    pub fn object_members_sep_by0(
        &mut self,
        #[builder(start_fn)] object: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] lbrace: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] pair: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] comma: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] rbrace: Vec<Symbol<T>>,
    ) -> &mut Self {
        let at = Location::caller();
        let _parts = self.delimited_sep_by0_parts_impl(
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

    /// Define an object-like member list that permits an optional trailing comma:
    /// - `Object -> LBrace Members RBrace`
    /// - `Members -> ε | Pair (Comma Pair)* | Pair (Comma Pair)* Comma`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn object_members_sep_by0_trailing_parts(
        &mut self,
        #[builder(start_fn)] object: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] lbrace: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] pair: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] comma: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] rbrace: Vec<Symbol<T>>,
    ) -> ObjectMembersParts {
        let at = Location::caller();
        let parts = self.delimited_sep_by0_trailing_parts_impl(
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

    /// Convenience wrapper for [`GrammarBuilder::object_members_sep_by0_trailing_parts`].
    #[builder(finish_fn = emit)]
    #[track_caller]
    pub fn object_members_sep_by0_trailing(
        &mut self,
        #[builder(start_fn)] object: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] lbrace: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] pair: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] comma: Vec<Symbol<T>>,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] rbrace: Vec<Symbol<T>>,
    ) -> &mut Self {
        let at = Location::caller();
        let _parts = self.delimited_sep_by0_trailing_parts_impl(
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

    fn terminated_by_set_parts_impl(
        &mut self,
        at: &'static Location<'static>,
        stmt: NonTerm,
        item: Vec<Symbol<T>>,
        terminators: Vec<T>,
        mode: TerminatorMode,
    ) -> TerminatorSetParts {
        let stmt_name = self
            .names
            .get(stmt.index())
            .cloned()
            .unwrap_or_else(|| "stmt".to_string());
        let terminator = self.internal_nt(&format!("terminator_set_{stmt_name}"));

        let mut seen = crate::hasher::HashSet::default();
        for kind in terminators {
            if !seen.insert(kind) {
                continue;
            }
            self.productions
                .push(Production::new(terminator, [Symbol::T(kind)]));
            self.production_sites.push(at);
        }

        let mut terminators1 = None;
        match mode {
            TerminatorMode::RequiredOne => {
                let mut rhs = item;
                rhs.push(Symbol::N(terminator));
                self.productions.push(Production::new(stmt, rhs));
                self.production_sites.push(at);
            }
            TerminatorMode::Optional => {
                self.productions.push(Production::new(stmt, item.clone()));
                self.production_sites.push(at);

                let mut rhs = item;
                rhs.push(Symbol::N(terminator));
                self.productions.push(Production::new(stmt, rhs));
                self.production_sites.push(at);
            }
            TerminatorMode::OneOrMore => {
                let terms = self.internal_nt(&format!("terminators1_{stmt_name}"));
                self.rep1(terms, terminator);
                terminators1 = Some(terms);

                let mut rhs = item;
                rhs.push(Symbol::N(terms));
                self.productions.push(Production::new(stmt, rhs));
                self.production_sites.push(at);
            }
        }

        TerminatorSetParts {
            terminator,
            terminators1,
        }
    }

    /// Define a “statement terminated by a terminator token set” pattern.
    ///
    /// This helper introduces internal helper non-terminals that are hidden by
    /// default in CST output:
    /// - `Terminator -> t1 | t2 | ...`
    /// - optionally: `Terminators1 -> Terminator | Terminators1 Terminator`
    ///
    /// # Terminator modes
    /// - [`TerminatorMode::RequiredOne`]: `Stmt -> Item Terminator`
    /// - [`TerminatorMode::Optional`]: `Stmt -> Item | Item Terminator`
    /// - [`TerminatorMode::OneOrMore`]: `Stmt -> Item Terminators1`
    ///
    /// Returns stable handles to the helper-generated internal symbols.
    #[builder(finish_fn = parts)]
    #[track_caller]
    pub fn terminated_by_set_parts(
        &mut self,
        #[builder(start_fn)] stmt: NonTerm,
        #[builder(with = |x: impl IntoRhs<T>| x.into_rhs())] item: Vec<Symbol<T>>,
        #[builder(with = FromIterator::from_iter)] terminators: Vec<T>,
        mode: TerminatorMode,
    ) -> TerminatorSetParts {
        let at = Location::caller();
        self.terminated_by_set_parts_impl(at, stmt, item, terminators, mode)
    }
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSON grammar definition built with `GrammarBuilder`.

use super::tokens::JsonTok;
use earley_parsing_core::grammar::{Grammar, GrammarBuildError, GrammarBuilderError};
use earley_parsing_core::{GrammarBuilder, NonTerm, n, nt_handles, rule_set, t};
use std::error::Error;
use std::fmt;

/// Errors that can occur while constructing the JSON reference grammar.
#[derive(Debug)]
pub enum JsonGrammarBuilderError {
    /// Error while using [`GrammarBuilder`] (e.g. invalid non-terminal name).
    Builder(GrammarBuilderError),
    /// Error while finalizing the grammar with [`GrammarBuilder::build`].
    Build(GrammarBuildError),
}

impl fmt::Display for JsonGrammarBuilderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Builder(error) => write!(f, "JSON grammar builder error: {error}"),
            Self::Build(error) => write!(f, "JSON grammar build error: {error}"),
        }
    }
}

impl Error for JsonGrammarBuilderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Builder(error) => Some(error),
            Self::Build(error) => Some(error),
        }
    }
}

impl From<GrammarBuilderError> for JsonGrammarBuilderError {
    fn from(value: GrammarBuilderError) -> Self {
        Self::Builder(value)
    }
}

impl From<GrammarBuildError> for JsonGrammarBuilderError {
    fn from(value: GrammarBuildError) -> Self {
        Self::Build(value)
    }
}

/// Build the JSON grammar using the core builder API.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This typically
/// indicates a bug in the grammar definition.
pub fn grammar_builder() -> Result<Grammar<JsonTok>, JsonGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("Value")?;
    let value = builder.start();
    nt_handles!(builder;
        object => Object,
        pair => Pair,
        array => Array,
    );

    rule_set!(builder, value =>
        [n!(object)]
        | [n!(array)]
        | [t!(JsonTok::String)]
        | [t!(JsonTok::Number)]
        | [t!(JsonTok::True)]
        | [t!(JsonTok::False)]
        | [t!(JsonTok::Null)]
    );

    let object_parts = builder
        .object_members_sep_by0_parts(object)
        .lbrace(&JsonTok::LBrace)
        .pair(pair)
        .comma(&JsonTok::Comma)
        .rbrace(&JsonTok::RBrace)
        .parts();

    rule_set!(
        builder,
        pair => [t!(JsonTok::String), t!(JsonTok::Colon), n!(value)]
    );

    let array_parts = builder
        .delimited_sep_by0_parts(array)
        .open(&JsonTok::LBracket)
        .item(value)
        .sep(&JsonTok::Comma)
        .close(&JsonTok::RBracket)
        .parts();

    let grammar = builder.build()?;

    debug_assert_eq!(
        grammar.start, value,
        "builder should preserve the initial start symbol"
    );
    debug_assert_eq!(
        grammar.pretty_nt(value),
        "Value",
        "grammar should preserve declared non-terminal names"
    );
    validate_internal_helpers(&grammar, object, pair, array, object_parts, array_parts);

    Ok(grammar)
}

#[allow(clippy::missing_panics_doc)]
fn validate_internal_helpers(
    grammar: &Grammar<JsonTok>,
    object: NonTerm,
    pair: NonTerm,
    array: NonTerm,
    object_parts: earley_parsing_core::grammar::ObjectMembersParts,
    array_parts: earley_parsing_core::grammar::DelimitedSepBy0Parts,
) {
    for nt in [object, pair, array] {
        debug_assert!(
            !grammar.is_internal(nt),
            "JSON grammar declared nonterminal {nt} should not be marked internal"
        );
    }

    for nt in [
        object_parts.members,
        object_parts.nonempty,
        array_parts.items,
        array_parts.nonempty,
    ] {
        debug_assert!(
            grammar.is_internal(nt),
            "JSON grammar helper-generated nonterminal {nt} should be marked internal"
        );
    }
}

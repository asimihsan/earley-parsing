// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Minimal Pkl type grammar fragments.
//!
//! This module exists to share the “type RHS” grammar used by expressions like
//! `is`/`as` across multiple Pkl grammars.

use crate::PklParseTok;
use crate::grammar::PklGrammarBuilderError;
use earley_parsing_core::{GrammarBuilder, NonTerm};

mod args;
mod base;
mod constrained;
mod function;
mod literals;
mod union;

/// Type-related nonterminals used by the current grammar fragments.
#[derive(Debug, Clone, Copy)]
pub struct TypeFragments {
    pub type_: NonTerm,
    pub type_union: NonTerm,
    pub type_union_has_default: NonTerm,
    pub default_type: NonTerm,
    pub type_nullable: NonTerm,
    pub type_primary: NonTerm,
    pub type_args_opt: NonTerm,
    pub type_args_tail: NonTerm,
}

impl TypeFragments {
    fn new(builder: &mut GrammarBuilder<PklParseTok>) -> Result<Self, PklGrammarBuilderError> {
        Ok(Self {
            type_: builder.nt("Type")?,
            type_union: builder.nt("TypeUnion")?,
            type_union_has_default: builder.nt("TypeUnionHasDefault")?,
            default_type: builder.nt("DefaultType")?,
            type_nullable: builder.nt("TypeNullable")?,
            type_primary: builder.nt("TypePrimary")?,
            type_args_opt: builder.nt("TypeArgsOpt")?,
            type_args_tail: builder.nt("TypeArgsTail")?,
        })
    }
}

/// Define the current type grammar fragments and return their nonterminals.
///
/// # Errors
/// Returns an error if non-terminal names collide or the underlying
/// [`GrammarBuilder`] rejects a rule definition.
pub fn define_type_current(
    builder: &mut GrammarBuilder<PklParseTok>,
) -> Result<TypeFragments, PklGrammarBuilderError> {
    let fragments = TypeFragments::new(builder)?;

    args::define_args(builder, &fragments);
    base::define_base(builder, &fragments);
    union::define_union(builder, &fragments);

    Ok(fragments)
}

/// Define the minimal type grammar used by older expr grammars.
///
/// # Errors
/// Returns an error if non-terminal names collide or the underlying
/// [`GrammarBuilder`] rejects a rule definition.
#[allow(dead_code)]
pub(super) fn define_type_v0_minimal(
    builder: &mut GrammarBuilder<PklParseTok>,
) -> Result<NonTerm, PklGrammarBuilderError> {
    Ok(define_type_current(builder)?.type_)
}

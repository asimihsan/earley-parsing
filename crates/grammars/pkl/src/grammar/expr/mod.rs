// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Minimal Pkl expression grammars used for fixture parsing + CST extraction.

mod atoms;
mod operators;
mod postfix;
mod strings;
mod v1;
mod v2;
mod v3;
mod v4;
mod v5;
mod v6;
mod v7;

use crate::grammar::PklGrammarBuilderError;
use crate::grammar::types::define_type_current;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::grammar::Grammar;
use earley_parsing_core::{GrammarBuilder, NonTerm, n, nt_handles, rule_set, t};

pub use v1::pkl_grammar_expr_v1;
pub use v2::pkl_grammar_expr_v2;
pub use v3::pkl_grammar_expr_v3;
pub use v4::pkl_grammar_expr_v4;
pub use v5::pkl_grammar_expr_v5;
pub use v6::pkl_grammar_expr_v6;
pub use v7::pkl_grammar_expr_v7;

pub(super) use v3::define_expr_v3;
pub(super) use v4::define_expr_v4;

/// Shared nonterminals for the current expression grammar.
#[derive(Debug, Clone, Copy)]
pub(super) struct ExprFragments {
    pub expr: NonTerm,
    pub expr_is_as: NonTerm,
    pub expr_cmp: NonTerm,
    pub atom: NonTerm,
    pub string_literal: NonTerm,
    pub string_body: NonTerm,
    pub string_piece: NonTerm,
    pub lparen_any: NonTerm,
    pub call_args_opt: NonTerm,
    pub postfix_suffix: NonTerm,
}

impl ExprFragments {
    fn new(builder: &mut GrammarBuilder<PklParseTok>) -> Result<Self, PklGrammarBuilderError> {
        nt_handles!(builder;
            expr => Expr,
            expr_is_as => ExprIsAs,
            expr_cmp => ExprCmp,
            atom => ExprAtom,
            string_literal => StringLiteral,
            string_body => StringBody,
            string_piece => StringPiece,
            lparen_any => LParenAny,
            call_args_opt => CallArgsOpt,
            postfix_suffix => PostfixSuffix,
        );

        Ok(Self {
            expr,
            expr_is_as,
            expr_cmp,
            atom,
            string_literal,
            string_body,
            string_piece,
            lparen_any,
            call_args_opt,
            postfix_suffix,
        })
    }
}

pub(super) fn define_expr_fragments_current(
    builder: &mut GrammarBuilder<PklParseTok>,
) -> Result<ExprFragments, PklGrammarBuilderError> {
    let fragments = ExprFragments::new(builder)?;
    let type_fragments = define_type_current(builder)?;

    strings::define_strings(builder, &fragments);
    postfix::define_postfix(builder, &fragments);
    atoms::define_atoms(builder, &fragments);
    operators::define_operators(builder, &fragments, type_fragments.type_)?;

    Ok(fragments)
}

fn define_expr_current(
    builder: &mut GrammarBuilder<PklParseTok>,
) -> Result<NonTerm, PklGrammarBuilderError> {
    Ok(define_expr_fragments_current(builder)?.expr)
}

/// Build the current Pkl expression grammar using fragment modules.
///
/// # Errors
/// Returns an error if the grammar could not be constructed.
pub fn pkl_grammar_expr_current() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("ExprFile")?;
    let file = builder.start();

    let expr = define_expr_current(&mut builder)?;
    rule_set!(
        builder,
        file => [n!(expr), t!(PklParseTok::Base(PklTok::Eof))]
    );

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    Ok(grammar)
}

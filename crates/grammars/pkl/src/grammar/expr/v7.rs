// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Expr v7 retained for compatibility; forwards to current fragment-based grammar.

use crate::PklParseTok;
use crate::grammar::PklGrammarBuilderError;
use crate::grammar::expr::pkl_grammar_expr_current;
use earley_parsing_core::grammar::Grammar;

/// Build the v7 expression grammar.
///
/// This delegates to [`pkl_grammar_expr_current`].
///
/// # Errors
/// Returns an error if the grammar could not be constructed.
pub fn pkl_grammar_expr_v7() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    pkl_grammar_expr_current()
}

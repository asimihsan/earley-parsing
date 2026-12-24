// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::PklParseTok;
use crate::grammar::PklGrammarBuilderError;
use crate::grammar::module::pkl_grammar_module_current;
use earley_parsing_core::grammar::Grammar;

/// Build the legacy v4 module grammar by delegating to the current module grammar.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This indicates a
/// bug in the grammar definition.
pub fn pkl_grammar_v4() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    pkl_grammar_module_current()
}

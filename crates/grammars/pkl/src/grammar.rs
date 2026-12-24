// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Minimal Pkl grammars used to validate lexer/token structure with CST extraction.

use earley_parsing_core::grammar::{GrammarBuildError, GrammarBuilderError};
use std::error::Error;
use std::fmt;

mod expr;
mod module;
mod types;

pub use expr::{
    pkl_grammar_expr_current, pkl_grammar_expr_v1, pkl_grammar_expr_v2, pkl_grammar_expr_v3,
    pkl_grammar_expr_v4, pkl_grammar_expr_v5, pkl_grammar_expr_v6, pkl_grammar_expr_v7,
};
pub use module::{
    pkl_grammar_module_current, pkl_grammar_v0, pkl_grammar_v1, pkl_grammar_v2, pkl_grammar_v3,
    pkl_grammar_v4,
};

/// Errors that can occur while constructing the minimal Pkl grammar.
#[derive(Debug)]
pub enum PklGrammarBuilderError {
    /// Error while using [`GrammarBuilder`] (e.g. invalid non-terminal name).
    Builder(GrammarBuilderError),
    /// Error while finalizing the grammar with [`GrammarBuilder::build`].
    Build(GrammarBuildError),
}

impl fmt::Display for PklGrammarBuilderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Builder(error) => write!(f, "Pkl grammar builder error: {error}"),
            Self::Build(error) => write!(f, "Pkl grammar build error: {error}"),
        }
    }
}

impl Error for PklGrammarBuilderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Builder(error) => Some(error),
            Self::Build(error) => Some(error),
        }
    }
}

impl From<GrammarBuilderError> for PklGrammarBuilderError {
    fn from(value: GrammarBuilderError) -> Self {
        Self::Builder(value)
    }
}

impl From<GrammarBuildError> for PklGrammarBuilderError {
    fn from(value: GrammarBuildError) -> Self {
        Self::Build(value)
    }
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Harness APIs for the Pkl frontend.

use crate::grammar::{PklGrammarBuilderError, pkl_grammar_module_current};
use crate::lex::{LexCurrentError, lex_current};
use crate::splitting::apply_kind_splitting;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::{LexToken, ParseOptions, ParseResult, Parser};
use std::error::Error;
use std::fmt;

/// Errors that can occur while lexing Pkl input in token-stream mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PklLexError {
    /// Errors emitted by the current token-stream lexer.
    Current(LexCurrentError),
}

impl fmt::Display for PklLexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Current(error) => write!(f, "{error}"),
        }
    }
}

impl Error for PklLexError {}

impl From<LexCurrentError> for PklLexError {
    fn from(value: LexCurrentError) -> Self {
        Self::Current(value)
    }
}

impl PklLexError {
    /// Byte offset where the error occurred, if available.
    #[must_use]
    pub const fn byte_index(&self) -> Option<usize> {
        match self {
            Self::Current(error) => match error {
                LexCurrentError::UnexpectedByte { byte_idx, .. } => Some(*byte_idx),
                LexCurrentError::UnterminatedBlockComment { start }
                | LexCurrentError::UnterminatedBackquotedIdentifier { start }
                | LexCurrentError::NonCharBoundarySpan { start, .. } => Some(*start),
                LexCurrentError::BackquotedIdentifierContainsNewline { newline_pos } => {
                    Some(*newline_pos)
                }
            },
        }
    }
}

/// Errors that can occur while parsing Pkl input.
#[derive(Debug)]
pub enum PklParseError {
    /// Lexing failed for the input.
    Lex(PklLexError),
    /// Building the current grammar failed.
    Grammar(PklGrammarBuilderError),
}

impl fmt::Display for PklParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lex(error) => write!(f, "lex error: {error}"),
            Self::Grammar(error) => write!(f, "grammar error: {error}"),
        }
    }
}

impl Error for PklParseError {}

impl From<PklLexError> for PklParseError {
    fn from(value: PklLexError) -> Self {
        Self::Lex(value)
    }
}

impl From<LexCurrentError> for PklParseError {
    fn from(value: LexCurrentError) -> Self {
        Self::Lex(PklLexError::Current(value))
    }
}

impl From<PklGrammarBuilderError> for PklParseError {
    fn from(value: PklGrammarBuilderError) -> Self {
        Self::Grammar(value)
    }
}

/// Dump tokens from Pkl input.
///
/// # Errors
/// Returns an error if the current lexer cannot tokenize the input.
pub fn dump_tokens(input: &str) -> Result<Vec<LexToken<PklTok>>, PklLexError> {
    let full_tokens = lex_current(input)?;
    Ok(full_tokens
        .into_iter()
        .map(|token| LexToken::new_without_lexeme(token.base_kind, token.span))
        .collect())
}

/// Parse an entire Pkl module from text input.
///
/// # Errors
/// Returns an error if lexing fails or the current grammar cannot be built.
pub fn parse_module(
    input: &str,
    options: ParseOptions,
) -> Result<ParseResult<PklParseTok>, PklParseError> {
    let mut full_tokens = lex_current(input)?;
    apply_kind_splitting(&mut full_tokens);
    let tokens: Vec<LexToken<PklParseTok>> = full_tokens
        .into_iter()
        .map(|token| LexToken::new_without_lexeme(token.parse_kind, token.span))
        .collect();

    let grammar = pkl_grammar_module_current()?;
    let parser = Parser::new(grammar);
    Ok(parser.parse(&tokens, options))
}

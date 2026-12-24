// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Deterministic v6 lexer for a non-string subset of Pkl.
//!
//! This module is retained for parity tests, but now delegates to the current
//! lexer implementation.

use crate::FullToken;
use crate::lex::current::{LexCurrentError, lex_current};

/// Errors that can occur while lexing with the v6 subset lexer.
pub type LexV6Error = LexCurrentError;

/// Lex a Pkl input into significant tokens + gap metadata for a non-string subset.
///
/// This matches the v6 behavior and forwards to [`lex_current`].
///
/// # Errors
/// Returns an error if the input contains unsupported syntax for this subset.
pub fn lex_v6_doc_comment_shebang_and_identifiers(
    input: &str,
) -> Result<Vec<FullToken>, LexV6Error> {
    lex_current(input)
}

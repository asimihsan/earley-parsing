// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Pkl lexing modules.
//!
//! Pkl’s full lexer is stateful (strings + interpolation). This module starts
//! with a small deterministic v0 lexer for a non-string subset, intended to be
//! expanded incrementally with parity tests against upstream.

pub mod archive;
mod current;
mod cursor;
pub mod scan;
mod state;
mod support;

pub use current::{LexCurrentError, lex_current};

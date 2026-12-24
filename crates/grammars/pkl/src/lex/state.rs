// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Lexer state placeholders for string/interpolation modes.

#![allow(dead_code)]

/// High-level lexer state used by future stateful string lexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexerState {
    /// Default mode (not inside a string literal).
    Default,
    /// Inside a string literal (normal or raw).
    InString,
    /// Inside a string interpolation expression.
    InInterpolation,
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Core library for Earley Parsing.

#![deny(clippy::panic)]
#![deny(clippy::unwrap_used)]
// Unit tests use `expect()` and may intentionally panic; permit these in test
// builds so Clippy lints do not break the build.
#![cfg_attr(test, allow(clippy::expect_used, clippy::panic))]

pub mod analysis;
pub mod cst;
pub(crate) mod earley;
pub mod event;
pub mod forest;
pub mod grammar;
pub mod hasher;
pub mod local_lexing;
pub mod parser;
pub mod span;
pub mod test_util;
pub mod token;
#[cfg(feature = "events")]
pub mod trace;

mod macros;

// Re-export key types for convenience
pub use grammar::{GrammarBuilder, GrammarBuilderError, NonTerm, Symbol};
pub use local_lexing::{
    AllMaximalByLength, KeepAll, LexConfig, LexConfigError, Lexed, LongestThenPriority, Selector,
    SelectorMeta, TerminalLex, TerminalTier, TextParseError, TriviaConfig, TriviaMode,
};
pub use parser::{
    ExpectedTerminal, ParseError, ParseOptions, ParseResult, ParseStats, ParseStatsMode, Parser,
    TextParseLimits, TextParseMode, TextParseOptions, TextParseStats,
};
pub use span::Span;
pub use token::{LexToken, TokenKind, TokenLike};

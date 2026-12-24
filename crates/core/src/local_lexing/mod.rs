// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Text-mode parsing via local-lexing-style (parse-driven) per-terminal lexing.
//!
//! The text-mode engine:
//! - parses `&str` with a sparse chart keyed by byte positions,
//! - uses a deterministic per-position pipeline (**closure → lex/select → scan**),
//! - lexes only demanded terminals (plus configured globals / cohort expansion),
//! - supports **lexical ambiguity** (multiple token kinds and/or multiple lengths)
//!   controlled by an explicit selector policy, and
//! - caches lexing results by `(terminal, start)` for performance.
//!
//! ## Trivia / Layout (whitespace, comments)
//! This crate supports two strategies:
//!
//! - **Track B (ergonomic, default)**: enable [`TriviaMode::Canonicalize`] to skip
//!   trivia via position canonicalization (`canon(k)`). This is fast and pleasant
//!   for JSON-like languages, but trivia is not represented in the grammar/forest.
//! - **Track A (principled)**: keep trivia terminals real tokens and rewrite the
//!   grammar using [`crate::grammar::transform::inject_layout`] so trivia is consumed
//!   explicitly via an injected `Layout` nonterminal.
//!
//! Current restrictions:
//! - Strict mode requires non-empty tokens (`end > start`).
//! - ε-length tokens (`end == start`) are supported only in the recovery pass
//!   when `TextParseMode::RecoveryEnabled` is used.
//! - All token ends must be UTF-8 boundaries (`input.is_char_boundary(end)`).

mod config;
mod driver;
mod error;
mod selector;
mod tier;
mod types;

pub use config::{LexConfig, LexConfigError, TriviaConfig, TriviaMode};
pub use error::{TextLimitKind, TextParseError};
pub use selector::{AllMaximalByLength, KeepAll, LongestThenPriority, Selector, SelectorMeta};
pub use tier::TerminalTier;
pub use types::{Lexed, TerminalLex};

pub(crate) use config::{CompiledLex, TerminalId};
pub(crate) use driver::parse_text_unbounded;

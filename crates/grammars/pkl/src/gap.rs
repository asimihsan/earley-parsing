// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Gap (trivia) metadata between significant Pkl tokens.
//!
//! Upstream Pkl parsing decisions depend on **token kinds** plus **gap metadata**
//! computed while skipping trivia/affixes. In upstream Java this is represented
//! via `newLinesBetween` and `precededBySemicolon`.
//!
//! This crate uses the reusable [`GapInfo`] type from `earley-parsing-helpers`.
//! Pkl then lowers this metadata into context-free parsing by splitting a small
//! set of token kinds.

pub use earley_parsing_helpers::lex::GapInfo;

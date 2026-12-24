// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! JSONC (JSON with comments) lexer.
//!
//! This module is intentionally **separate** from [`crate::json`] so that strict
//! JSON conformance remains unchanged. The grammar is the same; only the lexer
//! differs by treating comments as whitespace:
//! - `// ...` line comments
//! - `/* ... */` block comments
//!
//! Note: trailing commas and other non-JSON extensions are **not** supported
//! here; only comment skipping is provided.

pub mod lexer;

pub use crate::json::{JsonTok, grammar_builder};
pub use lexer::lex;

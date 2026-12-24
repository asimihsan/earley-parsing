// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Shared scanning helpers for the deterministic Pkl lexer versions.
//!
//! These helpers are intentionally tiny and low-level. Versioned lexers (`v0`,
//! `v1`, `v2`, …) should keep all behavior decisions in their own modules, and
//! use this module only for mechanical scanning work.

pub(super) use crate::lex::cursor::{checked_slice, starts_with};
pub(super) use crate::lex::scan::ident::{is_ident_start, scan_ident};
pub(super) use crate::lex::scan::numbers::{NumberKind, scan_dot_number, scan_number};
pub(super) use crate::lex::scan::trivia::{consume_newline, skip_trivia_and_affixes};

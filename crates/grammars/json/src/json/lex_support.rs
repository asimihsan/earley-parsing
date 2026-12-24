// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Shared lexer helpers for JSON-like tokenization.
//!
//! This module is a thin re-export layer for JSON scanners that live in
//! `earley-parsing-helpers`.

pub use earley_parsing_helpers::lex::json::{scan_literal, scan_number, scan_string};

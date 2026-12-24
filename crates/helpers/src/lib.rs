// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Helper utilities for authoring language frontends on top of `earley-parsing`.
//!
//! This crate is intentionally small in v0 and focuses on:
//! - **Lexing primitives**: reusable scanners (e.g., JSON strings / numbers).
//! - **Text-mode local-lexing ergonomics**: small helpers for building
//!   [`earley_parsing_core::local_lexing::LexConfig`] values.
//! - **Expression-evaluation primitives**: language-neutral arithmetic IR and
//!   deterministic evaluator plumbing for consumer-owned runtime contexts.
//!
//! This crate is **not** for:
//! - new parsing algorithms,
//! - grammar-fragment helpers that require internal nonterminal allocation
//!   (those currently live in `earley-parsing-core`),
//! - consumer runtime/layout policy (fallback semantics remain consumer-owned).

#![deny(clippy::panic)]
#![deny(clippy::unwrap_used)]
// Unit tests use `expect()` / `unwrap()` and may intentionally panic; permit these
// in test builds so Clippy lints do not break the build.
#![cfg_attr(test, allow(clippy::expect_used, clippy::panic, clippy::unwrap_used))]

pub mod cookbook;
pub mod expr_eval;
pub mod lex;
pub mod local_lexing;

/// Source-preserving edit composition and correspondence.
pub mod source_edit;

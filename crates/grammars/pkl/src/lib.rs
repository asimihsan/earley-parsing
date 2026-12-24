// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Experimental Pkl frontend scaffolding for `earley-parsing`.
//!
//! This crate exists to make Pkl work *incremental and reviewable* without
//! prematurely redesigning the local-lexing engine for Pkl’s stateful strings
//! and same-line rules.
//!
//! In v0, this crate provides:
//! - a token-kind inventory ([`PklTok`]) aligned to upstream Java `Token`,
//! - a small fixture directory (`tests/fixtures/*.pkl`) plus harness wiring tests,
//! - harness APIs (`dump_tokens`, `parse_module`) wired to the current lexer and
//!   module grammar for early integration testing.

pub mod full_token;
pub mod gap;
pub mod grammar;
pub mod harness;
pub mod lex;
pub mod parse_kind;
pub mod splitting;
pub mod token_dump;
pub mod tokens;

pub use full_token::FullToken;
pub use gap::GapInfo;
pub use harness::parse_module;
pub use lex::lex_current;
pub use parse_kind::PklParseTok;
pub use tokens::PklTok;

#[cfg(feature = "legacy")]
pub use grammar::{
    pkl_grammar_expr_v1, pkl_grammar_expr_v2, pkl_grammar_expr_v3, pkl_grammar_expr_v4,
    pkl_grammar_expr_v5, pkl_grammar_expr_v6, pkl_grammar_expr_v7, pkl_grammar_v0, pkl_grammar_v1,
    pkl_grammar_v2, pkl_grammar_v3, pkl_grammar_v4,
};

#[cfg(feature = "legacy")]
pub use lex::{
    archive::LexV0Error, archive::LexV1Error, archive::LexV2Error, archive::LexV3Error,
    archive::LexV4Error, archive::LexV5Error, archive::LexV6Error, archive::lex_v0_non_string,
    archive::lex_v1_basic_strings, archive::lex_v2_basic_string_escapes,
    archive::lex_v3_multiline_strings, archive::lex_v4_raw_strings,
    archive::lex_v5_string_interpolation, archive::lex_v6_doc_comment_shebang_and_identifiers,
};

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Helpers for text-mode local lexing.

pub mod cohorts;
pub mod composition;
pub mod config;
pub mod kit;
pub mod language_kit;
pub mod source_role;
pub mod table_terminal_lex;

pub use cohorts::{keyword_ident_cohort, operator_family_cohort};
pub use composition::{TriviaProfileBasic, keyword_group, operator_group, trivia_profile_basic};
pub use config::{LexConfigBuilder, canonicalize_trivia_config};
pub use kit::{TextLexerKit, TextLexerKitBuilder};
pub use language_kit::TextLanguageKit;
pub use source_role::SourceRole;
pub use table_terminal_lex::{TableTerminalLex, TableTerminalLexBuilder};

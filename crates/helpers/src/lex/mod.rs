// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Reusable lexing / scanning primitives.

pub mod ascii;
pub mod backquoted_ident;
pub mod gap_validation;
pub mod json;
pub mod keywords;
pub mod numbers;
pub mod punct;
pub mod strings;
pub mod trivia;
pub mod trivia_scanners;
pub mod unicode_ident;

pub use gap_validation::{
    GapValidationError, are_offsets_adjacent, is_same_line_without_semicolon,
    is_semicolon_free_gap, validate_adjacent_offsets, validate_same_line_without_semicolon,
    validate_semicolon_free_gap,
};
pub use punct::{scan_punct_table, scan_punct_table_str};
pub use strings::{
    CookedStringLiteralError, CookedStringLiteralPolicy, EscapePolicy, cook_quoted_string_literal,
};
pub use trivia::{
    CommentScanConfig, GapInfo, LineCommentPrefixConfig, TriviaScanConfig, consume_newline,
    scan_shebang_line, skip_block_comment, skip_inline_trivia, skip_line_comment,
    skip_prefixed_line_comment, skip_trivia_and_affixes,
};
pub use trivia_scanners::{
    LineCommentPrefixFollow, scan_backslash_newline_continuation, scan_block_comment,
    scan_horizontal_ws, scan_line_comment, scan_line_comment_with_prefix, scan_newline,
};

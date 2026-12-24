// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Trivia scanning helpers (whitespace/comments/shebang).

use crate::GapInfo;
use earley_parsing_helpers::lex::trivia;
use earley_parsing_helpers::lex::trivia::TriviaScanConfig;

/// Consume a newline sequence starting at `pos`.
pub const fn consume_newline(bytes: &[u8], pos: &mut usize) {
    trivia::consume_newline(bytes, pos);
}

/// Scan a shebang line starting at `start`, returning the end position.
#[must_use]
pub fn scan_shebang_line(bytes: &[u8], start: usize) -> Option<usize> {
    trivia::scan_shebang_line(bytes, start)
}

/// Skip whitespace/comments, updating `gap` with newline/semicolon metadata.
///
/// # Errors
/// Returns the error produced by `mk_unterminated_block_comment` if a block
/// comment is not terminated.
pub fn skip_trivia_and_affixes<E>(
    bytes: &[u8],
    pos: &mut usize,
    gap: &mut GapInfo,
    mk_unterminated_block_comment: impl Fn(usize) -> E,
) -> Result<(), E> {
    trivia::skip_trivia_and_affixes(
        bytes,
        pos,
        gap,
        TriviaScanConfig::default(),
        mk_unterminated_block_comment,
    )
}

/// Skip trivia but preserve doc comments as significant tokens.
///
/// # Errors
/// Returns the error produced by `mk_unterminated_block_comment` if a block
/// comment is not terminated.
pub fn skip_trivia_and_affixes_preserving_doc_comments<E>(
    bytes: &[u8],
    pos: &mut usize,
    gap: &mut GapInfo,
    mk_unterminated_block_comment: impl Fn(usize) -> E,
) -> Result<(), E> {
    let config = TriviaScanConfig {
        comments: trivia::CommentScanConfig {
            preserve_doc_comments: true,
            ..trivia::CommentScanConfig::default()
        },
        ..TriviaScanConfig::default()
    };

    trivia::skip_trivia_and_affixes(bytes, pos, gap, config, mk_unterminated_block_comment)
}

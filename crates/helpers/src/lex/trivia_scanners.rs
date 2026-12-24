// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Reusable byte scanners for trivia/comment terminals.
//!
//! These scanners are intentionally tiny and compatible with
//! `TextLexerKitBuilder::scanner_bytes_option`, so language crates can wire
//! them directly as terminal scanners.

use memchr::{memchr2, memmem};

fn has_prefix(bytes: &[u8], start: usize, prefix: &[u8]) -> bool {
    bytes
        .get(start..)
        .is_some_and(|rest| rest.starts_with(prefix))
}

/// Follow policy for prefix line comments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineCommentPrefixFollow {
    /// The prefix alone starts a line comment.
    Any,
    /// The prefix starts a line comment only before horizontal whitespace,
    /// newline, carriage return, or EOF.
    WhitespaceOrLineEnd,
}

impl LineCommentPrefixFollow {
    fn accepts(self, bytes: &[u8], pos: usize) -> bool {
        match self {
            Self::Any => true,
            Self::WhitespaceOrLineEnd => matches!(
                bytes.get(pos).copied(),
                None | Some(b' ' | b'\t' | b'\n' | b'\r')
            ),
        }
    }
}

/// Scan consecutive ASCII whitespace (`' '`, `'\t'`, `'\n'`, `'\r'`).
///
/// Returns the exclusive end offset of the run starting at `start`.
/// Returns `None` if `start` is out of bounds or does not begin with ASCII
/// whitespace.
#[must_use]
pub fn scan_ascii_ws(bytes: &[u8], start: usize) -> Option<usize> {
    if !matches!(
        bytes.get(start).copied(),
        Some(b' ' | b'\t' | b'\n' | b'\r')
    ) {
        return None;
    }

    let mut end = start + 1;
    while end < bytes.len() && matches!(bytes[end], b' ' | b'\t' | b'\n' | b'\r') {
        end += 1;
    }
    Some(end)
}

/// Scan consecutive horizontal ASCII whitespace (`' '` or `'\t'`).
///
/// Returns the exclusive end offset of the run starting at `start`.
/// Returns `None` if `start` is out of bounds or does not begin with horizontal
/// whitespace.
#[must_use]
pub fn scan_horizontal_ws(bytes: &[u8], start: usize) -> Option<usize> {
    if !matches!(bytes.get(start).copied(), Some(b' ' | b'\t')) {
        return None;
    }

    let mut end = start + 1;
    while end < bytes.len() && matches!(bytes[end], b' ' | b'\t') {
        end += 1;
    }
    Some(end)
}

/// Scan a single newline sequence (`\n`, `\r\n`, or bare `\r`).
///
/// Returns the exclusive end offset of the newline sequence beginning at
/// `start`. Returns `None` if `start` is out of bounds or does not begin with a
/// newline byte.
#[must_use]
pub fn scan_newline(bytes: &[u8], start: usize) -> Option<usize> {
    match bytes.get(start).copied() {
        Some(b'\n') => Some(start + 1),
        Some(b'\r') => {
            if bytes.get(start + 1) == Some(&b'\n') {
                Some(start + 2)
            } else {
                Some(start + 1)
            }
        }
        _ => None,
    }
}

/// Scan a `//...` line comment.
///
/// Returns the exclusive end offset right before the next newline byte (`\n` or
/// `\r`) or EOF. The newline terminator is not consumed.
/// Returns `None` if `start` does not begin with `//`.
#[must_use]
pub fn scan_line_comment(bytes: &[u8], start: usize) -> Option<usize> {
    scan_line_comment_with_prefix(bytes, start, b"//", LineCommentPrefixFollow::Any)
}

/// Scan a prefix line comment.
///
/// Returns the exclusive end offset right before the next newline byte (`\n` or
/// `\r`) or EOF. The newline terminator is not consumed.
/// Returns `None` when `start` does not begin with `prefix` or when `follow`
/// rejects the byte immediately after the prefix.
///
/// # Examples
/// ```rust
/// use earley_parsing_helpers::lex::{
///     LineCommentPrefixFollow, scan_line_comment_with_prefix,
/// };
///
/// assert_eq!(
///     scan_line_comment_with_prefix(
///         b"# note\nvalue",
///         0,
///         b"#",
///         LineCommentPrefixFollow::WhitespaceOrLineEnd,
///     ),
///     Some(6),
/// );
/// assert_eq!(
///     scan_line_comment_with_prefix(
///         b"#abc",
///         0,
///         b"#",
///         LineCommentPrefixFollow::WhitespaceOrLineEnd,
///     ),
///     None,
/// );
/// ```
#[must_use]
pub fn scan_line_comment_with_prefix(
    bytes: &[u8],
    start: usize,
    prefix: &[u8],
    follow: LineCommentPrefixFollow,
) -> Option<usize> {
    if prefix.is_empty() || !has_prefix(bytes, start, prefix) {
        return None;
    }

    let comment_start = start + prefix.len();
    if !follow.accepts(bytes, comment_start) {
        return None;
    }
    let rel = memchr2(b'\n', b'\r', &bytes[comment_start..]).unwrap_or(bytes.len() - comment_start);
    Some(comment_start + rel)
}

/// Scan a backslash-newline logical continuation.
///
/// The scanner accepts `\` followed by optional horizontal whitespace and then
/// a newline sequence (`\n`, `\r\n`, or bare `\r`). It returns the exclusive
/// end offset after the newline sequence.
///
/// # Examples
/// ```rust
/// use earley_parsing_helpers::lex::scan_backslash_newline_continuation;
///
/// assert_eq!(scan_backslash_newline_continuation(b"\\\nnext", 0), Some(2));
/// assert_eq!(scan_backslash_newline_continuation(b"\\ nope", 0), None);
/// ```
#[must_use]
pub fn scan_backslash_newline_continuation(bytes: &[u8], start: usize) -> Option<usize> {
    if bytes.get(start).copied() != Some(b'\\') {
        return None;
    }
    let mut cursor = start + 1;
    while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
        cursor += 1;
    }
    scan_newline(bytes, cursor)
}

/// Scan a `/* ... */` block comment.
///
/// Returns the exclusive end offset immediately after the closing `*/`.
/// Returns `None` if `start` does not begin with `/*` or if no closing
/// terminator exists before EOF.
#[must_use]
pub fn scan_block_comment(bytes: &[u8], start: usize) -> Option<usize> {
    if !has_prefix(bytes, start, b"/*") {
        return None;
    }

    let comment_start = start + 2;
    let rel = memmem::find(&bytes[comment_start..], b"*/")?;
    Some(comment_start + rel + 2)
}

#[cfg(test)]
mod tests {
    use super::{
        LineCommentPrefixFollow, scan_ascii_ws, scan_backslash_newline_continuation,
        scan_block_comment, scan_horizontal_ws, scan_line_comment, scan_line_comment_with_prefix,
        scan_newline,
    };

    #[test]
    fn ascii_ws_scanner_handles_all_ascii_whitespace_variants() {
        assert_eq!(scan_ascii_ws(b" \t\r\nfoo", 0), Some(4));
        assert_eq!(scan_ascii_ws(b"x\n", 1), Some(2));
        assert_eq!(scan_ascii_ws(b"x", 0), None);
    }

    #[test]
    fn horizontal_ws_scanner_handles_spaces_and_tabs() {
        assert_eq!(scan_horizontal_ws(b" \t\tfoo", 0), Some(3));
        assert_eq!(scan_horizontal_ws(b"x \t", 1), Some(3));
        assert_eq!(scan_horizontal_ws(b"x", 0), None);
    }

    #[test]
    fn newline_scanner_handles_lf_crlf_and_cr() {
        assert_eq!(scan_newline(b"\n", 0), Some(1));
        assert_eq!(scan_newline(b"\r\n", 0), Some(2));
        assert_eq!(scan_newline(b"\r", 0), Some(1));
        assert_eq!(scan_newline(b"x", 0), None);
    }

    #[test]
    fn line_comment_scanner_handles_newline_and_eof_termination() {
        assert_eq!(scan_line_comment(b"// a\nx", 0), Some(4));
        assert_eq!(scan_line_comment(b"// a", 0), Some(4));
        assert_eq!(scan_line_comment(b"/ a", 0), None);
    }

    #[test]
    fn prefix_line_comment_scanner_can_require_whitespace_or_line_end() {
        assert_eq!(
            scan_line_comment_with_prefix(
                b"# Source: x\nbox",
                0,
                b"#",
                LineCommentPrefixFollow::WhitespaceOrLineEnd
            ),
            Some(11)
        );
        assert_eq!(
            scan_line_comment_with_prefix(
                b"#\nbox",
                0,
                b"#",
                LineCommentPrefixFollow::WhitespaceOrLineEnd
            ),
            Some(1)
        );
        assert_eq!(
            scan_line_comment_with_prefix(
                b"#fff5d9",
                0,
                b"#",
                LineCommentPrefixFollow::WhitespaceOrLineEnd
            ),
            None
        );
    }

    #[test]
    fn backslash_newline_continuation_scanner_requires_physical_newline() {
        assert_eq!(scan_backslash_newline_continuation(b"\\\nnext", 0), Some(2));
        assert_eq!(
            scan_backslash_newline_continuation(b"\\ \t\r\nnext", 0),
            Some(5)
        );
        assert_eq!(scan_backslash_newline_continuation(b"\\ trailing", 0), None);
        assert_eq!(scan_backslash_newline_continuation(b"x\\\n", 0), None);
    }

    #[test]
    fn block_comment_scanner_handles_terminated_and_unterminated_comments() {
        assert_eq!(scan_block_comment(b"/* a */x", 0), Some(7));
        assert_eq!(scan_block_comment(b"/* a ", 0), None);
        assert_eq!(scan_block_comment(b"/**/", 0), Some(4));
    }
}

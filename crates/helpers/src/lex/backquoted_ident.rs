// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Backquoted identifier scanning helpers.
//!
//! Some languages (including Pkl) support identifiers wrapped in backquotes
//! (`` `...` ``). This helper intentionally provides only “safe boundary”
//! scanning:
//! - it finds the terminating backquote,
//! - rejects newlines inside the identifier,
//! - and reports an unterminated identifier at EOF.
//!
//! It does **not** validate any semantics of the contents.

use memchr::memchr3;

/// Errors from [`scan_backquoted_identifier`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackquotedIdentifierScanError {
    /// The input at `pos` does not begin with `` ` ``.
    ExpectedOpenBackquote {
        /// Byte position where a backquote was expected.
        pos: usize,
    },
    /// A newline byte was encountered before the closing backquote.
    DisallowedNewline {
        /// Byte position of the disallowed newline byte.
        newline_pos: usize,
    },
    /// The identifier was not terminated before EOF.
    Unterminated {
        /// Byte position of the opening backquote.
        start: usize,
    },
}

/// Scan a backquoted identifier starting at `start`.
///
/// On success, returns the end offset (exclusive) after the closing backquote.
///
/// This scanner is intentionally minimal and matches the upstream Pkl lexer:
/// - terminates on the next `` ` `` byte,
/// - rejects `\n` and `\r`,
/// - and fails if EOF is reached before a closing backquote.
///
/// # Errors
/// Returns an error when:
/// - `start` is not positioned at a backquote,
/// - a newline is encountered,
/// - or the identifier is unterminated before EOF.
pub fn scan_backquoted_identifier(
    bytes: &[u8],
    start: usize,
) -> Result<usize, BackquotedIdentifierScanError> {
    if bytes.get(start) != Some(&b'`') {
        return Err(BackquotedIdentifierScanError::ExpectedOpenBackquote { pos: start });
    }

    let scan_start = start + 1;
    let Some(rel) = memchr3(b'`', b'\n', b'\r', &bytes[scan_start..]) else {
        return Err(BackquotedIdentifierScanError::Unterminated { start });
    };
    let pos = scan_start + rel;

    match bytes[pos] {
        b'`' => Ok(pos + 1),
        b'\n' | b'\r' => Err(BackquotedIdentifierScanError::DisallowedNewline { newline_pos: pos }),
        _ => unreachable!("memchr3 should only match one of the requested bytes"),
    }
}

/// Convenience wrapper over [`scan_backquoted_identifier`] that returns `None`
/// on any failure.
#[must_use]
pub fn scan_backquoted_identifier_lenient(bytes: &[u8], start: usize) -> Option<usize> {
    scan_backquoted_identifier(bytes, start).ok()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{
        BackquotedIdentifierScanError, scan_backquoted_identifier,
        scan_backquoted_identifier_lenient,
    };

    #[test]
    fn scan_backquoted_identifier_rejects_when_not_at_backquote() {
        let bytes = b"abc";
        assert_eq!(
            scan_backquoted_identifier(bytes, 0),
            Err(BackquotedIdentifierScanError::ExpectedOpenBackquote { pos: 0 })
        );
        assert_eq!(scan_backquoted_identifier_lenient(bytes, 0), None);
    }

    #[test]
    fn scan_backquoted_identifier_accepts_empty_and_nonempty_idents() {
        for bytes in [b"``" as &[u8], b"`a`", b"`a b`", "`π`".as_bytes()] {
            let end = scan_backquoted_identifier(bytes, 0).unwrap();
            assert_eq!(end, bytes.len(), "input={}", String::from_utf8_lossy(bytes));
        }
    }

    #[test]
    fn scan_backquoted_identifier_rejects_newlines_before_close() {
        let bytes = b"`a\nb`";
        assert_eq!(
            scan_backquoted_identifier(bytes, 0),
            Err(BackquotedIdentifierScanError::DisallowedNewline { newline_pos: 2 })
        );
    }

    #[test]
    fn scan_backquoted_identifier_rejects_cr_before_close() {
        let bytes = b"`a\rb`";
        assert_eq!(
            scan_backquoted_identifier(bytes, 0),
            Err(BackquotedIdentifierScanError::DisallowedNewline { newline_pos: 2 })
        );
    }

    #[test]
    fn scan_backquoted_identifier_rejects_unterminated_at_eof() {
        let bytes = b"`a";
        assert_eq!(
            scan_backquoted_identifier(bytes, 0),
            Err(BackquotedIdentifierScanError::Unterminated { start: 0 })
        );
    }
}

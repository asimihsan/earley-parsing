// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! ASCII scanning helpers.
//!
//! These functions operate on `&[u8]` and byte offsets. They are suitable for:
//! - token-stream lexers (scan the full input),
//! - text-mode local-lexing [`earley_parsing_core::local_lexing::TerminalLex`]
//!   implementations (scan at a demanded position).

/// Return `true` if `byte` can begin an ASCII identifier.
///
/// Identifier start is: `[A-Za-z_]`.
#[must_use]
pub const fn is_ident_start_ascii(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

/// Return `true` if `byte` can continue an ASCII identifier.
///
/// Identifier continue is: `[A-Za-z0-9_]`.
#[must_use]
pub const fn is_ident_continue_ascii(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Scan an ASCII identifier starting at `start`.
///
/// Returns `Some(end)` if `bytes[start..end]` is a valid identifier, otherwise
/// `None`.
#[must_use]
pub fn scan_ident_ascii(bytes: &[u8], start: usize) -> Option<usize> {
    let &first = bytes.get(start)?;
    if !is_ident_start_ascii(first) {
        return None;
    }

    let mut end = start + 1;
    while end < bytes.len() && is_ident_continue_ascii(bytes[end]) {
        end += 1;
    }
    Some(end)
}

/// Scan a run of ASCII whitespace starting at `start`.
///
/// This recognizes: space, tab, newline (`\n`), carriage return (`\r`).
///
/// Returns the end offset. If the byte at `start` is not whitespace, returns
/// `start`.
#[must_use]
pub const fn scan_whitespace_ascii(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() {
        match bytes[end] {
            b' ' | b'\t' | b'\n' | b'\r' => end += 1,
            _ => break,
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use super::{scan_ident_ascii, scan_whitespace_ascii};

    #[test]
    fn scan_ident_ascii_accepts_ascii_idents() {
        let bytes = b"_x abc123 x_0";
        assert_eq!(scan_ident_ascii(bytes, 0), Some(2));
        assert_eq!(scan_ident_ascii(bytes, 3), Some(9));
        assert_eq!(scan_ident_ascii(bytes, 10), Some(13));
    }

    #[test]
    fn scan_ident_ascii_rejects_invalid_start() {
        let bytes = b"1abc";
        assert_eq!(scan_ident_ascii(bytes, 0), None);
    }

    #[test]
    fn scan_whitespace_ascii_scans_runs() {
        let bytes = b" \t\r\n  x";
        assert_eq!(scan_whitespace_ascii(bytes, 0), 6);
        assert_eq!(scan_whitespace_ascii(bytes, 6), 6);
    }
}

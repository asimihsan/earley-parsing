// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Unicode identifier scanning helpers.
//!
//! This module provides a small, reusable “identifier scanner” for lexers.
//! It uses `unicode-ident` for `XID_Start` / `XID_Continue`, and extends those
//! rules with the very common ASCII underscore convention:
//!
//! - start: `XID_Start` or `_`
//! - continue: `XID_Continue` or `_`
//!
//! The scanning API is byte-offset based (`start` and returned `end`) so it can
//! be used by:
//! - token-stream lexers, and
//! - text-mode local lexing (`TerminalLex`) implementations.

use super::ascii::{is_ident_continue_ascii, is_ident_start_ascii, scan_ident_ascii};

/// Return `true` if `ch` can begin an identifier.
#[must_use]
pub fn is_ident_start_unicode(ch: char) -> bool {
    if ch.is_ascii() {
        return is_ident_start_ascii(ch as u8);
    }
    unicode_ident::is_xid_start(ch)
}

/// Return `true` if `ch` can continue an identifier.
#[must_use]
pub fn is_ident_continue_unicode(ch: char) -> bool {
    if ch.is_ascii() {
        return is_ident_continue_ascii(ch as u8);
    }
    unicode_ident::is_xid_continue(ch)
}

/// Scan a Unicode identifier starting at byte offset `start`.
///
/// Returns `Some(end)` when `input[start..end]` is a valid identifier, otherwise
/// `None`.
///
/// This returns `None` if `start` is not a UTF-8 boundary.
#[must_use]
pub fn scan_ident_unicode(input: &str, start: usize) -> Option<usize> {
    if start >= input.len() {
        return None;
    }
    if !input.is_char_boundary(start) {
        return None;
    }

    let mut iter = input[start..].char_indices();
    let (first_off, first) = iter.next()?;
    debug_assert_eq!(first_off, 0);
    if !is_ident_start_unicode(first) {
        return None;
    }

    let mut end = start + first.len_utf8();

    // Fast path: if the identifier starts with ASCII, scan the ASCII run on raw bytes.
    //
    // Important: we cannot return early here, because identifiers like `ifπ`
    // are valid (Unicode continuation after ASCII prefix).
    if first.is_ascii() {
        let bytes = input.as_bytes();
        if let Some(ascii_end) = scan_ident_ascii(bytes, start) {
            end = ascii_end;
        }
    }

    // Continue scanning with Unicode rules from the first non-ASCII byte (or after
    // the ASCII run). `end` is always a UTF-8 boundary here because ASCII bytes
    // are single-byte.
    let base = end;
    for (off, ch) in input[base..].char_indices() {
        if !is_ident_continue_unicode(ch) {
            break;
        }
        end = base + off + ch.len_utf8();
    }

    Some(end)
}

#[cfg(test)]
mod tests {
    use super::{is_ident_continue_unicode, is_ident_start_unicode, scan_ident_unicode};

    #[test]
    fn unicode_ident_start_continue_match_ascii_rules() {
        assert!(is_ident_start_unicode('_'));
        assert!(is_ident_start_unicode('a'));
        assert!(!is_ident_start_unicode('0'));

        assert!(is_ident_continue_unicode('_'));
        assert!(is_ident_continue_unicode('a'));
        assert!(is_ident_continue_unicode('0'));
    }

    #[test]
    fn scan_ident_unicode_accepts_ascii_and_unicode_idents() {
        let input = "_x abc123 π1 变量1 ifπ";
        let cases = [
            ("_x", "_x"),
            ("abc123", "abc123"),
            ("π1", "π1"),
            ("变量1", "变量1"),
            ("ifπ", "ifπ"),
        ];

        for (needle, expected) in cases {
            let start = input.find(needle).expect("needle present");
            let end = scan_ident_unicode(input, start).expect("scan");
            assert_eq!(&input[start..end], expected, "needle={needle:?}");
        }
    }

    #[test]
    fn scan_ident_unicode_rejects_digit_start() {
        let input = "1abc";
        assert_eq!(scan_ident_unicode(input, 0), None);
    }

    #[test]
    fn scan_ident_unicode_rejects_non_boundary_start() {
        let input = "πx";
        // 'π' is 2 bytes in UTF-8, so start=1 is not a boundary.
        assert_eq!(scan_ident_unicode(input, 1), None);
    }
}

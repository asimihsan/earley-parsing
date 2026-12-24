// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Keyword scanning helpers built on top of identifier scanners.
//!
//! Many languages define keywords as a subset of identifiers: a token is first
//! scanned as an identifier, then classified as either a keyword (from a table)
//! or a generic identifier.
//!
//! These helpers centralize that “scan ident then table-lookup” pattern.

use super::ascii::scan_ident_ascii;
use super::unicode_ident::scan_ident_unicode;

/// Scan an ASCII keyword (identifier-aware).
///
/// This only matches if `bytes[start..end]` is a valid ASCII identifier and
/// exactly equals `keyword`.
#[must_use]
pub fn scan_keyword_ascii(bytes: &[u8], start: usize, keyword: &[u8]) -> Option<usize> {
    let end = scan_ident_ascii(bytes, start)?;
    if &bytes[start..end] == keyword {
        Some(end)
    } else {
        None
    }
}

/// Scan an ASCII identifier and map it to a keyword payload, if any.
///
/// This only matches if the identifier lexeme exactly equals one of the
/// keywords in `table`.
#[must_use]
pub fn scan_keyword_table_ascii<'a, P: Copy>(
    bytes: &[u8],
    start: usize,
    table: &'a [(&'a [u8], P)],
) -> Option<(usize, P)> {
    let end = scan_ident_ascii(bytes, start)?;
    let ident = &bytes[start..end];
    for (kw, payload) in table {
        if ident == *kw {
            return Some((end, *payload));
        }
    }
    None
}

/// Scan a Unicode keyword (identifier-aware).
///
/// This only matches if `input[start..end]` is a valid Unicode identifier (per
/// [`scan_ident_unicode`]) and exactly equals `keyword`.
#[must_use]
pub fn scan_keyword_unicode(input: &str, start: usize, keyword: &str) -> Option<usize> {
    let end = scan_ident_unicode(input, start)?;
    if &input[start..end] == keyword {
        Some(end)
    } else {
        None
    }
}

/// Scan a Unicode identifier and map it to a keyword payload, if any.
///
/// This only matches if the identifier lexeme exactly equals one of the
/// keywords in `table`.
#[must_use]
pub fn scan_keyword_table_unicode<'a, P: Copy>(
    input: &str,
    start: usize,
    table: &'a [(&'a str, P)],
) -> Option<(usize, P)> {
    let end = scan_ident_unicode(input, start)?;
    let ident = &input[start..end];
    for (kw, payload) in table {
        if ident == *kw {
            return Some((end, *payload));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{
        scan_keyword_ascii, scan_keyword_table_ascii, scan_keyword_table_unicode,
        scan_keyword_unicode,
    };

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Tok {
        If,
        For,
        Pi,
    }

    #[test]
    fn scan_keyword_ascii_matches_only_full_identifier() {
        let bytes = b"if iffy _if if_";
        assert_eq!(scan_keyword_ascii(bytes, 0, b"if"), Some(2));
        assert_eq!(scan_keyword_ascii(bytes, 3, b"if"), None, "iffy");
        assert_eq!(scan_keyword_ascii(bytes, 8, b"if"), None, "_if");
        assert_eq!(scan_keyword_ascii(bytes, 12, b"if"), None, "if_");
    }

    #[test]
    fn scan_keyword_table_ascii_returns_payload_for_exact_match() {
        let table: &[(&[u8], Tok)] = &[(b"if" as &[u8], Tok::If), (b"for" as &[u8], Tok::For)];

        let bytes = b"if for iff";
        assert_eq!(
            scan_keyword_table_ascii(bytes, 0, table),
            Some((2, Tok::If))
        );
        assert_eq!(
            scan_keyword_table_ascii(bytes, 3, table),
            Some((6, Tok::For))
        );
        assert_eq!(scan_keyword_table_ascii(bytes, 7, table), None);
    }

    #[test]
    fn unicode_keyword_scanning_is_identifier_aware() {
        let input = "if ifπ π 变量";
        assert_eq!(scan_keyword_unicode(input, 0, "if"), Some(2));

        let if_pi = input.find("ifπ").unwrap();
        assert_eq!(scan_keyword_unicode(input, if_pi, "if"), None);

        let pi = input.find("π").unwrap();
        assert_eq!(scan_keyword_unicode(input, pi, "π"), Some(pi + "π".len()));
    }

    #[test]
    fn scan_keyword_table_unicode_supports_unicode_keywords() {
        let table: &[(&str, Tok)] = &[("if", Tok::If), ("π", Tok::Pi)];
        let input = "if π 变量";

        assert_eq!(
            scan_keyword_table_unicode(input, 0, table),
            Some((2, Tok::If))
        );
        let pi = input.find("π").unwrap();
        assert_eq!(
            scan_keyword_table_unicode(input, pi, table),
            Some((pi + "π".len(), Tok::Pi))
        );
        let vars = input.find("变量").unwrap();
        assert_eq!(scan_keyword_table_unicode(input, vars, table), None);
    }
}

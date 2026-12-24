// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Punctuator/operator scanning helpers.
//!
//! Many languages have overlapping punctuators where correct tokenization
//! requires “maximal munch” (longest match), for example:
//! - `=`, `==`, `===`
//! - `<`, `<=`
//! - `&`, `&&`

/// Scan a punctuator/operator from a literal table using maximal munch.
///
/// The table is a list of `(literal, payload)` pairs. If multiple literals match,
/// the **longest** match is chosen. If multiple matching literals have the same
/// maximal length, the first one in the table is chosen (deterministic tie-break).
///
/// Returns `Some((end, payload))` where `end` is the byte offset after the match.
#[must_use]
pub fn scan_punct_table<'a, P: Copy>(
    bytes: &[u8],
    start: usize,
    table: &'a [(&'a [u8], P)],
) -> Option<(usize, P)> {
    if start >= bytes.len() {
        return None;
    }

    let mut best_len: usize = 0;
    let mut best: Option<(usize, P)> = None;

    for (lit, payload) in table {
        if lit.is_empty() {
            continue;
        }

        let end = start.checked_add(lit.len())?;
        if end > bytes.len() {
            continue;
        }
        if &bytes[start..end] != *lit {
            continue;
        }

        if lit.len() > best_len {
            best_len = lit.len();
            best = Some((end, *payload));
        }
    }

    best
}

/// Scan a punctuator/operator from a UTF-8 string-literal table.
///
/// This is a convenience wrapper around [`scan_punct_table`] for frontends that
/// store punctuator tables as `&str` literals.
///
/// # Example
/// ```rust
/// use earley_parsing_helpers::lex::punct::scan_punct_table_str;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// enum Tok { Lt, Shift, ShiftAssign }
///
/// let table = [("<", Tok::Lt), ("<<", Tok::Shift), ("<<=", Tok::ShiftAssign)];
/// let hit = scan_punct_table_str("é<<=x", 2, &table);
/// assert_eq!(hit, Some((5, Tok::ShiftAssign)));
/// assert_eq!(scan_punct_table_str("é<<=x", 1, &table), None);
/// ```
#[must_use]
pub fn scan_punct_table_str<P: Copy>(
    input: &str,
    start: usize,
    table: &[(&str, P)],
) -> Option<(usize, P)> {
    if start > input.len() {
        return None;
    }
    if !input.is_char_boundary(start) {
        return None;
    }

    let mut best_len: usize = 0;
    let mut best: Option<(usize, P)> = None;
    for (lit, payload) in table {
        if lit.is_empty() {
            continue;
        }
        let lit_bytes = lit.as_bytes();
        let end = start.checked_add(lit_bytes.len())?;
        if end > input.len() {
            continue;
        }
        if &input.as_bytes()[start..end] != lit_bytes {
            continue;
        }
        if lit_bytes.len() > best_len {
            best_len = lit_bytes.len();
            best = Some((end, *payload));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{scan_punct_table, scan_punct_table_str};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Tok {
        Eq,
        EqEq,
        EqEqEq,
        Plus,
        PlusPlus,
    }

    #[test]
    fn chooses_longest_match_for_overlapping_operators() {
        let table: &[(&[u8], Tok)] = &[
            (b"=" as &[u8], Tok::Eq),
            (b"==" as &[u8], Tok::EqEq),
            (b"===" as &[u8], Tok::EqEqEq),
        ];

        let input = b"===x";
        assert_eq!(scan_punct_table(input, 0, table), Some((3, Tok::EqEqEq)));
        assert_eq!(scan_punct_table(input, 1, table), Some((3, Tok::EqEq)));
        assert_eq!(scan_punct_table(input, 2, table), Some((3, Tok::Eq)));
    }

    #[test]
    fn returns_none_when_no_match() {
        let table: &[(&[u8], Tok)] = &[(b"==" as &[u8], Tok::EqEq)];
        assert_eq!(scan_punct_table(b"abc", 0, table), None);
    }

    #[test]
    fn tie_breaks_by_first_in_table_for_equal_length_duplicates() {
        let table: &[(&[u8], Tok)] =
            &[(b"++" as &[u8], Tok::PlusPlus), (b"++" as &[u8], Tok::Plus)];
        assert_eq!(scan_punct_table(b"++", 0, table), Some((2, Tok::PlusPlus)));
    }

    #[test]
    fn string_table_wrapper_chooses_longest_match() {
        let table: &[(&str, Tok)] = &[("<", Tok::Eq), ("<<", Tok::EqEq), ("<<=", Tok::EqEqEq)];
        assert_eq!(
            scan_punct_table_str("<<=x", 0, table),
            Some((3, Tok::EqEqEq))
        );
    }
}

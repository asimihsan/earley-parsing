// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Identifier scanning helpers.

use earley_parsing_helpers::lex::ascii;
use earley_parsing_helpers::lex::unicode_ident;

/// Return whether `byte` can begin an ASCII identifier.
#[must_use]
pub const fn is_ident_start(byte: u8) -> bool {
    ascii::is_ident_start_ascii(byte)
}

/// Scan an ASCII identifier starting at `pos`, advancing `pos` if found.
pub fn scan_ident(bytes: &[u8], pos: &mut usize) {
    let start = *pos;
    debug_assert!(start < bytes.len());
    if let Some(end) = ascii::scan_ident_ascii(bytes, start) {
        *pos = end;
    }
}

fn is_ident_start_pkl(ch: char) -> bool {
    ch == '$' || unicode_ident::is_ident_start_unicode(ch)
}

fn is_ident_continue_pkl(ch: char) -> bool {
    ch == '$' || unicode_ident::is_ident_continue_unicode(ch)
}

/// Scan a Pkl identifier (Unicode + `$`) and return the end position.
#[must_use]
pub fn scan_ident_pkl(input: &str, start: usize) -> Option<usize> {
    if start >= input.len() {
        return None;
    }
    if !input.is_char_boundary(start) {
        return None;
    }

    let mut chars = input[start..].chars();
    let first = chars.next()?;
    if !is_ident_start_pkl(first) {
        return None;
    }

    let mut end = start + first.len_utf8();
    for ch in chars {
        if !is_ident_continue_pkl(ch) {
            break;
        }
        end += ch.len_utf8();
    }

    Some(end)
}

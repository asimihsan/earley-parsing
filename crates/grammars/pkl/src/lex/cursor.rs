// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Low-level cursor helpers for token-stream lexing.

#![allow(dead_code)]

use crate::GapInfo;

/// Byte cursor with gap metadata (placeholder for future stateful lexing).
#[derive(Debug, Clone, Copy)]
pub struct Cursor<'a> {
    /// Source bytes.
    pub bytes: &'a [u8],
    /// Current byte offset.
    pub pos: usize,
    /// Gap metadata relative to the previous significant token.
    pub gap: GapInfo,
}

impl<'a> Cursor<'a> {
    /// Create a new cursor from input text.
    #[must_use]
    pub fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            gap: GapInfo::default(),
        }
    }
}

/// Slice `input` with UTF-8 boundary checks.
pub fn checked_slice<E>(
    input: &str,
    start: usize,
    end: usize,
    mk_error: impl FnOnce(usize, usize) -> E,
) -> Result<&str, E> {
    if !input.is_char_boundary(start) || !input.is_char_boundary(end) {
        return Err(mk_error(start, end));
    }
    Ok(&input[start..end])
}

/// Return whether `haystack[start..]` begins with `pat`.
pub fn starts_with(haystack: &[u8], start: usize, pat: &[u8]) -> bool {
    haystack.len() >= start.saturating_add(pat.len()) && haystack[start..].starts_with(pat)
}

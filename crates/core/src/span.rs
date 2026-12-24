// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Span type for representing ranges in the input with invariant enforcement.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::Range;

/// A span representing a range `[start, end)` in the input.
///
/// **Invariant**: `start <= end` - the span must be properly ordered and may be empty.
/// This invariant is enforced at construction time to prevent common indexing errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    /// Create a new span from `start` to `end` (exclusive).
    ///
    /// # Panics
    ///
    /// Panics if `start > end`, as this would create an inverted span.
    #[inline]
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        assert!(start <= end, "inverted span [{start},{end})");
        Self { start, end }
    }

    /// Create a new **non-empty** span from `start` to `end` (exclusive).
    ///
    /// # Panics
    ///
    /// Panics if `start >= end`, as this would create an empty or inverted span.
    #[inline]
    #[must_use]
    pub fn non_empty(start: usize, end: usize) -> Self {
        assert!(start < end, "empty or inverted span [{start},{end})");
        Self { start, end }
    }

    /// Get the start index (inclusive).
    #[inline]
    #[must_use]
    pub const fn start(self) -> usize {
        self.start
    }

    /// Get the end index (exclusive).
    #[inline]
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }

    /// Get the length of the span.
    #[inline]
    #[must_use]
    pub const fn len(self) -> usize {
        self.end - self.start
    }

    /// Check if the span is empty.
    #[inline]
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Convert to a `Range<usize>` for use with slicing operations.
    #[inline]
    #[must_use]
    pub const fn as_range(self) -> Range<usize> {
        Range {
            start: self.start,
            end: self.end,
        }
    }
}

impl From<(usize, usize)> for Span {
    #[inline]
    fn from((start, end): (usize, usize)) -> Self {
        Self::new(start, end)
    }
}

impl From<Range<usize>> for Span {
    #[inline]
    fn from(range: Range<usize>) -> Self {
        Self::new(range.start, range.end)
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{},{})", self.start, self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_creation_and_accessors() {
        let span = Span::new(5, 10);
        assert_eq!(span.start(), 5);
        assert_eq!(span.end(), 10);
        assert_eq!(span.len(), 5);
        assert!(!span.is_empty());
    }

    #[test]
    fn span_as_range() {
        let span = Span::new(2, 7);
        let range = span.as_range();
        assert_eq!(range, 2..7);
    }

    #[test]
    fn span_from_tuple() {
        let span: Span = (3, 8).into();
        assert_eq!(span.start(), 3);
        assert_eq!(span.end(), 8);
    }

    #[test]
    fn span_from_range() {
        let span: Span = (1..6).into();
        assert_eq!(span.start(), 1);
        assert_eq!(span.end(), 6);
    }

    #[test]
    fn span_empty_allowed() {
        let span = Span::new(5, 5);
        assert!(span.is_empty());
    }

    #[test]
    #[should_panic(expected = "inverted span [10,5)")]
    fn span_inverted_panics() {
        let _ = Span::new(10, 5);
    }

    #[test]
    #[should_panic(expected = "empty or inverted span [5,5)")]
    fn span_non_empty_panics_on_empty() {
        let _ = Span::non_empty(5, 5);
    }
}

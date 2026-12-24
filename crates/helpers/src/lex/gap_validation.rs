// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Reusable gap/adjacency validation helpers.
//!
//! These helpers are intentionally language-agnostic and operate on
//! [`super::trivia::GapInfo`] plus offset pairs.

//!
//! A same-line boundary excludes both a logical line break and a semicolon.
//! Adjacency compares the byte offsets for equality.

use super::trivia::GapInfo;

/// Validation failure kinds for gap/adjacency checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapValidationError {
    /// At least one newline exists where a same-line token boundary is required.
    LineBreakBetween,
    /// A semicolon exists where semicolon-separated forms are disallowed.
    SemicolonBetween,
    /// Two spans/offsets are not directly adjacent.
    NotAdjacent,
}

/// Return `true` when the token boundary is same-line and semicolon-free.
///
/// This is equivalent to Pkl-style "no newline and no semicolon" restrictions.
///
/// # Example (Pkl-style same-line call gating)
/// ```rust
/// use earley_parsing_helpers::lex::{GapInfo, is_same_line_without_semicolon};
///
/// let same_line = GapInfo {
///     newlines_between: 0,
///     preceded_by_semicolon: false,
/// };
/// let after_break = GapInfo {
///     newlines_between: 1,
///     preceded_by_semicolon: false,
/// };
///
/// assert!(is_same_line_without_semicolon(same_line));
/// assert!(!is_same_line_without_semicolon(after_break));
/// ```
#[must_use]
pub const fn is_same_line_without_semicolon(gap: GapInfo) -> bool {
    gap.newlines_between == 0 && !gap.preceded_by_semicolon
}

/// Return `true` when no semicolon appears in the gap.
#[must_use]
pub const fn is_semicolon_free_gap(gap: GapInfo) -> bool {
    !gap.preceded_by_semicolon
}

/// Return `true` when two offsets are directly adjacent (`lhs_end == rhs_start`).
#[must_use]
pub const fn are_offsets_adjacent(lhs_end: usize, rhs_start: usize) -> bool {
    lhs_end == rhs_start
}

/// Validate that a gap is same-line and semicolon-free.
///
/// # Errors
/// Returns:
/// - [`GapValidationError::LineBreakBetween`] when a newline exists,
/// - [`GapValidationError::SemicolonBetween`] when a semicolon exists.
///
/// # Example
/// ```rust
/// use earley_parsing_helpers::lex::{
///     GapInfo, GapValidationError, validate_same_line_without_semicolon,
/// };
///
/// let semicolon_gap = GapInfo {
///     newlines_between: 0,
///     preceded_by_semicolon: true,
/// };
/// assert_eq!(
///     validate_same_line_without_semicolon(semicolon_gap),
///     Err(GapValidationError::SemicolonBetween),
/// );
/// ```
pub const fn validate_same_line_without_semicolon(gap: GapInfo) -> Result<(), GapValidationError> {
    if gap.newlines_between > 0 {
        return Err(GapValidationError::LineBreakBetween);
    }
    if gap.preceded_by_semicolon {
        return Err(GapValidationError::SemicolonBetween);
    }
    Ok(())
}

/// Validate that no semicolon appears in the gap.
///
/// # Errors
/// Returns [`GapValidationError::SemicolonBetween`] when a semicolon exists.
pub const fn validate_semicolon_free_gap(gap: GapInfo) -> Result<(), GapValidationError> {
    if gap.preceded_by_semicolon {
        return Err(GapValidationError::SemicolonBetween);
    }
    Ok(())
}

/// Validate adjacency using token/span offsets.
///
/// This is useful for rules like Pkl `]]` adjacency checks.
///
/// # Errors
/// Returns [`GapValidationError::NotAdjacent`] when offsets are not adjacent.
///
/// # Example (Pkl interpolation boundary)
/// ```rust
/// use earley_parsing_helpers::lex::{GapValidationError, validate_adjacent_offsets};
///
/// assert_eq!(validate_adjacent_offsets(12, 12), Ok(()));
/// assert_eq!(
///     validate_adjacent_offsets(12, 13),
///     Err(GapValidationError::NotAdjacent),
/// );
/// ```
pub const fn validate_adjacent_offsets(
    lhs_end: usize,
    rhs_start: usize,
) -> Result<(), GapValidationError> {
    if are_offsets_adjacent(lhs_end, rhs_start) {
        Ok(())
    } else {
        Err(GapValidationError::NotAdjacent)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GapValidationError, are_offsets_adjacent, is_same_line_without_semicolon,
        validate_adjacent_offsets, validate_same_line_without_semicolon,
        validate_semicolon_free_gap,
    };
    use crate::lex::trivia::GapInfo;

    #[test]
    fn same_line_without_semicolon_validation_matches_gap_flags() {
        let same = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: false,
        };
        let newline = GapInfo {
            newlines_between: 1,
            preceded_by_semicolon: false,
        };
        let semicolon = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: true,
        };

        assert!(is_same_line_without_semicolon(same));
        assert_eq!(validate_same_line_without_semicolon(same), Ok(()));
        assert_eq!(
            validate_same_line_without_semicolon(newline),
            Err(GapValidationError::LineBreakBetween)
        );
        assert_eq!(
            validate_same_line_without_semicolon(semicolon),
            Err(GapValidationError::SemicolonBetween)
        );
        assert_eq!(
            validate_semicolon_free_gap(semicolon),
            Err(GapValidationError::SemicolonBetween)
        );
    }

    #[test]
    fn adjacency_validation_uses_offsets() {
        assert!(are_offsets_adjacent(10, 10));
        assert!(!are_offsets_adjacent(10, 11));
        assert_eq!(validate_adjacent_offsets(4, 4), Ok(()));
        assert_eq!(
            validate_adjacent_offsets(4, 5),
            Err(GapValidationError::NotAdjacent)
        );
    }
}

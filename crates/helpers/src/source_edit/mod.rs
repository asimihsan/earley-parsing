// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Source-bound, lossless edit composition for language frontends.
//!
//! Every operand addresses one immutable document. A retained fragment carries
//! its original interval, so moving bytes retains provenance without comparing
//! their content. New text has no invented origin. Grammar-specific trivia
//! ownership and semantic admission belong to the caller.

mod attachment;
mod layout;
mod line;
mod mapping;
mod plan;

use earley_parsing_core::Span;
use std::ops::Range;

pub use attachment::{
    AttachedStatementLine, LineAttachmentError, TrailingTriviaDecision, TrailingTriviaPolicy,
};
pub use layout::{LayoutError, LexicalOrigin, LexicalPiece, SourceLayout};
pub use line::{LineEndingError, PhysicalLine, PhysicalLineEnding};
pub use mapping::{Affinity, MappedPiece, MappingKind, SourceMap, SourceMapView};
pub use plan::{EditPlan, OwnedEditPlan, OwnedTextEdit};

/// Immutable bytes against which edit operands are validated.
#[derive(Debug)]
pub struct SourceText {
    text: String,
}

impl SourceText {
    /// Own a source snapshot. Equal bytes in another snapshot are not its operands.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    /// Exact original UTF-8 source.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Validate a half-open range, including an empty insertion boundary.
    ///
    /// # Errors
    /// Refuses reversed, out-of-bounds or split-character ranges.
    pub fn slice(&self, range: Range<usize>) -> Result<SourceSlice<'_>, EditError> {
        if range.start > range.end || range.end > self.text.len() {
            return Err(EditError::InvalidRange {
                range,
                source_len: self.text.len(),
            });
        }
        if !self.text.is_char_boundary(range.start) || !self.text.is_char_boundary(range.end) {
            return Err(EditError::SplitCharacter { range });
        }
        Ok(SourceSlice {
            source: self,
            span: Span::new(range.start, range.end),
        })
    }
}

/// A validated interval in one specific source snapshot.
#[derive(Clone, Copy, Debug)]
pub struct SourceSlice<'a> {
    source: &'a SourceText,
    span: Span,
}

impl<'a> SourceSlice<'a> {
    /// Original byte interval.
    #[must_use]
    pub const fn span(self) -> Span {
        self.span
    }

    /// The exact retained source bytes.
    #[must_use]
    pub fn text(self) -> &'a str {
        &self.source.text[self.span.as_range()]
    }
}

/// One replacement fragment. Retention is explicit rather than inferred from text.
#[derive(Clone, Debug)]
pub enum Fragment<'a> {
    /// Existing bytes whose provenance survives the edit.
    Retain(SourceSlice<'a>),
    /// Newly authored bytes, even if equal to an existing source substring.
    Insert(String),
}

/// An edit request whose target and retained fragments address original source.
#[derive(Clone, Debug)]
pub struct Edit<'a> {
    target: SourceSlice<'a>,
    fragments: Vec<Fragment<'a>>,
}

impl<'a> Edit<'a> {
    /// Replace a source interval with the ordered fragments. An empty fragment
    /// list deletes it; an empty target inserts at its validated boundary.
    #[must_use]
    pub const fn replace(target: SourceSlice<'a>, fragments: Vec<Fragment<'a>>) -> Self {
        Self { target, fragments }
    }

    /// Original interval replaced by this operation.
    #[must_use]
    pub const fn target(&self) -> SourceSlice<'a> {
        self.target
    }

    /// Replacement fragments in output order.
    #[must_use]
    pub fn fragments(&self) -> &[Fragment<'a>] {
        &self.fragments
    }
}

/// A source-edit construction or correspondence failure, with its operands.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
    /// A caller supplied a range outside the source interval.
    #[error("source range {range:?} is invalid for {source_len} bytes")]
    InvalidRange {
        /// Requested half-open range.
        range: Range<usize>,
        /// Snapshot byte length.
        source_len: usize,
    },
    /// An operand splits a UTF-8 code point.
    #[error("source range {range:?} splits a UTF-8 character")]
    SplitCharacter {
        /// Requested interval.
        range: Range<usize>,
    },
    /// A target or retained fragment belongs to another snapshot.
    #[error("edit operand {span} belongs to another source snapshot")]
    ForeignSource {
        /// Foreign interval, never interpreted against this snapshot.
        span: Span,
    },
    /// Edit order is ambiguous or replacement targets overlap.
    #[error("edit targets {previous} and {current} overlap or are not strictly ordered")]
    ConflictingTargets {
        /// Earlier target in caller order.
        previous: Span,
        /// Conflicting target.
        current: Span,
    },
    /// The same original bytes would survive in two output locations.
    #[error("retained origins {first} and {second} overlap; use inserted text for a copy")]
    DuplicateOrigin {
        /// Earlier original interval.
        first: Span,
        /// Overlapping original interval.
        second: Span,
    },
    /// Mapping a cursor requires an empty interval, not a selection.
    #[error("source interval {span} is nonempty; boundary mapping requires a cursor")]
    NonemptyBoundary {
        /// The selection supplied where a cursor was required.
        span: Span,
    },
    /// A boundary falls inside replaced/deleted text, without a retained point.
    #[error("source boundary {offset} with affinity {affinity:?} was changed in {changed}")]
    ChangedBoundary {
        /// Original byte offset.
        offset: usize,
        /// Requested side of the boundary.
        affinity: Affinity,
        /// Removed/replaced interval containing it.
        changed: Span,
    },
}

#[cfg(test)]
mod tests;

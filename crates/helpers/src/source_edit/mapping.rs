// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::{EditError, SourceSlice, SourceText};
use earley_parsing_core::Span;

/// Which adjacent retained byte owns an empty source interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Affinity {
    /// Follow the preceding source byte.
    Before,
    /// Follow the following source byte.
    After,
}

/// Disposition of one original interval. Changed bytes are not point-mapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingKind {
    /// Original bytes copied by the unchanged-source path.
    Preserved {
        /// Corresponding interval of identical candidate bytes.
        candidate: Span,
    },
    /// Original bytes explicitly retained by a replacement fragment.
    Relocated {
        /// Corresponding interval of identical candidate bytes.
        candidate: Span,
    },
    /// Bytes deleted without a replacement at that operation's target.
    Deleted,
    /// Bytes replaced by a region that need not have the same length/content.
    Replaced {
        /// Complete replacement region, not an inferred character correspondence.
        candidate: Span,
    },
}

/// One contiguous source interval and its typed disposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappedPiece {
    pub(super) original: Span,
    pub(super) kind: MappingKind,
}

impl MappedPiece {
    /// Original source interval.
    #[must_use]
    pub const fn original(self) -> Span {
        self.original
    }

    /// Disposition in the candidate.
    #[must_use]
    pub const fn kind(self) -> MappingKind {
        self.kind
    }
}

/// Correspondence produced by a validated edit plan, never reconstructed from text.
#[derive(Debug)]
pub struct SourceMap<'a> {
    pub(super) source: &'a SourceText,
    pub(super) pieces: Vec<MappedPiece>,
    pub(super) inserted: Vec<Span>,
    pub(super) candidate_len: usize,
}

/// Borrowed correspondence over either a live or detached validated plan.
/// The source identity and correspondence always come from the same plan.
#[derive(Debug, Clone, Copy)]
pub struct SourceMapView<'a> {
    pub(super) source: &'a SourceText,
    pub(super) pieces: &'a [MappedPiece],
    pub(super) inserted: &'a [Span],
    pub(super) candidate_len: usize,
}

impl SourceMap<'_> {
    /// Borrow this plan's correspondence without copying its pieces.
    #[must_use]
    pub fn view(&self) -> SourceMapView<'_> {
        SourceMapView {
            source: self.source,
            pieces: &self.pieces,
            inserted: &self.inserted,
            candidate_len: self.candidate_len,
        }
    }

    /// Map a source range into ordered pieces.
    ///
    /// # Errors
    /// Refuses an operand owned by another source snapshot.
    pub fn range(&self, slice: SourceSlice<'_>) -> Result<Vec<MappedPiece>, EditError> {
        self.view().range(slice)
    }

    /// Map a source boundary with explicit affinity.
    ///
    /// # Errors
    /// Refuses nonempty/foreign intervals or an affinity into changed bytes.
    pub fn boundary(
        &self,
        boundary: SourceSlice<'_>,
        affinity: Affinity,
    ) -> Result<usize, EditError> {
        self.view().boundary(boundary, affinity)
    }

    /// Candidate intervals with newly inserted bytes, in output order.
    #[must_use]
    pub fn inserted(&self) -> &[Span] {
        &self.inserted
    }
}

impl SourceMapView<'_> {
    /// Map a range into ordered pieces. Moved pieces can have a different output
    /// order; replaced/deleted pieces remain explicitly changed. Empty ranges
    /// produce no pieces: use `boundary` with explicit affinity for those.
    ///
    /// # Errors
    /// Refuses an operand owned by another source snapshot.
    pub fn range(&self, slice: SourceSlice<'_>) -> Result<Vec<MappedPiece>, EditError> {
        self.validate_source(slice)?;
        Ok(self
            .pieces
            .iter()
            .filter_map(|piece| {
                let start = piece.original.start().max(slice.span.start());
                let end = piece.original.end().min(slice.span.end());
                if start >= end {
                    return None;
                }
                let trim = |candidate: Span| {
                    Span::new(
                        candidate.start() + start - piece.original.start(),
                        candidate.start() + end - piece.original.start(),
                    )
                };
                let kind = match piece.kind {
                    MappingKind::Preserved { candidate } => MappingKind::Preserved {
                        candidate: trim(candidate),
                    },
                    MappingKind::Relocated { candidate } => MappingKind::Relocated {
                        candidate: trim(candidate),
                    },
                    MappingKind::Deleted => MappingKind::Deleted,
                    MappingKind::Replaced { candidate } => MappingKind::Replaced { candidate },
                };
                Some(MappedPiece {
                    original: Span::new(start, end),
                    kind,
                })
            })
            .collect())
    }

    /// Map an empty interval by its requested adjacent source byte.
    ///
    /// At the outside edges, `Before` maps source start to candidate start and
    /// `After` maps source end to candidate end. This includes inserted prefixes
    /// and suffixes without assigning them an original byte.
    ///
    /// # Errors
    /// Refuses nonempty/foreign intervals or an affinity into changed bytes.
    pub fn boundary(
        &self,
        boundary: SourceSlice<'_>,
        affinity: Affinity,
    ) -> Result<usize, EditError> {
        self.validate_source(boundary)?;
        if !boundary.span.is_empty() {
            return Err(EditError::NonemptyBoundary {
                span: boundary.span,
            });
        }
        let offset = boundary.span.start();
        if offset == 0 && affinity == Affinity::Before {
            return Ok(0);
        }
        if offset == self.source.text.len() && affinity == Affinity::After {
            return Ok(self.candidate_len);
        }
        for piece in self.pieces {
            let contains = match affinity {
                Affinity::Before => {
                    piece.original.start() < offset && offset <= piece.original.end()
                }
                Affinity::After => {
                    piece.original.start() <= offset && offset < piece.original.end()
                }
            };
            if contains {
                return match piece.kind {
                    MappingKind::Preserved { candidate } | MappingKind::Relocated { candidate } => {
                        Ok(candidate.start() + offset - piece.original.start())
                    }
                    MappingKind::Deleted | MappingKind::Replaced { .. } => {
                        Err(EditError::ChangedBoundary {
                            offset,
                            affinity,
                            changed: piece.original,
                        })
                    }
                };
            }
        }
        // The only uncovered snapshot is empty; its outside affinities above
        // already returned. Keep the failure typed if that invariant changes.
        Err(EditError::ChangedBoundary {
            offset,
            affinity,
            changed: boundary.span,
        })
    }

    /// Candidate intervals with newly inserted bytes, in output order.
    #[must_use]
    pub const fn inserted(&self) -> &[Span] {
        self.inserted
    }

    fn validate_source(&self, slice: SourceSlice<'_>) -> Result<(), EditError> {
        if std::ptr::eq(self.source, slice.source) {
            Ok(())
        } else {
            Err(EditError::ForeignSource { span: slice.span })
        }
    }
}

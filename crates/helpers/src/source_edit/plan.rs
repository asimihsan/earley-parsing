// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::{
    Edit, EditError, Fragment, MappedPiece, MappingKind, SourceMap, SourceMapView, SourceSlice,
    SourceText,
};
use earley_parsing_core::Span;
use std::ops::Range;

/// A validated edit composition and the correspondence derived while emitting it.
///
/// Construction refuses multiple retention of the same original byte. Copying
/// text is still possible through `Fragment::Insert`, with no false provenance.
#[derive(Debug)]
pub struct EditPlan<'a> {
    edits: Vec<Edit<'a>>,
    candidate: String,
    mapping: SourceMap<'a>,
}

impl<'a> EditPlan<'a> {
    /// Compose ordered, disjoint original-source edits into one candidate.
    /// An empty list is the identity operation. Coincident insertions are
    /// refused; combine their fragments into one explicitly ordered insertion.
    ///
    /// # Errors
    /// Refuses foreign operands, conflicting targets and duplicated origins.
    pub fn compose(source: &'a SourceText, edits: Vec<Edit<'a>>) -> Result<Self, EditError> {
        validate_operands(source, &edits)?;
        let mut candidate = String::new();
        let mut retained = Vec::new();
        let mut inserted = Vec::new();
        let mut replacements = Vec::new();
        let mut cursor = 0;
        for edit in &edits {
            emit_retained(
                source,
                Span::new(cursor, edit.target.span.start()),
                false,
                &mut candidate,
                &mut retained,
            );
            let replacement_start = candidate.len();
            for fragment in &edit.fragments {
                match fragment {
                    Fragment::Retain(slice) => {
                        emit_retained(source, slice.span, true, &mut candidate, &mut retained);
                    }
                    Fragment::Insert(text) => {
                        let start = candidate.len();
                        candidate.push_str(text);
                        if candidate.len() > start {
                            inserted.push(Span::new(start, candidate.len()));
                        }
                    }
                }
            }
            replacements.push((
                edit.target.span,
                Span::new(replacement_start, candidate.len()),
            ));
            cursor = edit.target.span.end();
        }
        emit_retained(
            source,
            Span::new(cursor, source.text.len()),
            false,
            &mut candidate,
            &mut retained,
        );
        retained.sort_by_key(|piece| piece.original.start());
        for pair in retained.windows(2) {
            if pair[0].original.end() > pair[1].original.start() {
                return Err(EditError::DuplicateOrigin {
                    first: pair[0].original,
                    second: pair[1].original,
                });
            }
        }
        let mut pieces = retained.clone();
        for (original, replacement) in replacements {
            let mut cursor = original.start();
            for kept in retained.iter().filter(|piece| {
                piece.original.start() < original.end() && piece.original.end() > original.start()
            }) {
                emit_changed(
                    cursor,
                    kept.original.start().min(original.end()),
                    replacement,
                    &mut pieces,
                );
                cursor = cursor.max(kept.original.end().min(original.end()));
            }
            emit_changed(cursor, original.end(), replacement, &mut pieces);
        }
        pieces.sort_by_key(|piece| piece.original.start());
        let mapping = SourceMap {
            source,
            pieces,
            inserted,
            candidate_len: candidate.len(),
        };
        Ok(Self {
            edits,
            candidate,
            mapping,
        })
    }

    /// Exact candidate bytes produced by these edits.
    #[must_use]
    pub fn candidate(&self) -> &str {
        &self.candidate
    }

    /// Validated edits, all in the original snapshot's coordinates.
    #[must_use]
    pub fn edits(&self) -> &[Edit<'a>] {
        &self.edits
    }

    /// Original-to-candidate correspondence, including moved source slices.
    #[must_use]
    pub const fn mapping(&self) -> &SourceMap<'a> {
        &self.mapping
    }

    /// Detach validated transaction bytes and correspondence from the parsed
    /// source's lifetime. The result can be held across an asynchronous preview
    /// without reconstructing retained fragments or their provenance.
    #[must_use]
    pub fn into_owned(self) -> OwnedEditPlan {
        let source = SourceText::new(self.mapping.source.text());
        let edits = self
            .edits
            .into_iter()
            .map(|edit| {
                let replacement = edit
                    .fragments
                    .into_iter()
                    .map(|fragment| match fragment {
                        Fragment::Retain(slice) => slice.text().to_owned(),
                        Fragment::Insert(text) => text,
                    })
                    .collect();
                OwnedTextEdit {
                    target: edit.target.span,
                    replacement,
                }
            })
            .collect();
        OwnedEditPlan {
            source,
            edits,
            candidate: self.candidate,
            pieces: self.mapping.pieces,
            inserted: self.mapping.inserted,
        }
    }
}

/// One validated original-coordinate replacement, detached from a parsed source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedTextEdit {
    target: Span,
    replacement: String,
}

impl OwnedTextEdit {
    /// Original source interval replaced by this operation.
    #[must_use]
    pub const fn target(&self) -> Span {
        self.target
    }

    /// Exact replacement bytes, including any explicitly retained source text.
    #[must_use]
    pub fn replacement(&self) -> &str {
        &self.replacement
    }
}

/// A validated source transaction that owns its bytes and correspondence.
///
/// Construction is only possible by detaching an [`EditPlan`]. The edits are
/// ordered original-coordinate replacements; their candidate and mapping were
/// checked together before the parsed source was released.
#[derive(Debug)]
pub struct OwnedEditPlan {
    source: SourceText,
    edits: Vec<OwnedTextEdit>,
    candidate: String,
    pieces: Vec<MappedPiece>,
    inserted: Vec<Span>,
}

impl OwnedEditPlan {
    /// Original snapshot bytes against which this transaction was validated.
    #[must_use]
    pub fn original_source(&self) -> &str {
        self.source.text()
    }

    /// Exact candidate bytes produced by the validated edits.
    #[must_use]
    pub fn candidate(&self) -> &str {
        &self.candidate
    }

    /// Ordered, disjoint edits in original-source byte coordinates.
    #[must_use]
    pub fn edits(&self) -> &[OwnedTextEdit] {
        &self.edits
    }

    /// Validate a source interval against the owned snapshot before mapping it.
    ///
    /// # Errors
    /// Refuses reversed, out-of-bounds or split-character ranges.
    pub fn source_slice(&self, range: Range<usize>) -> Result<SourceSlice<'_>, EditError> {
        self.source.slice(range)
    }

    /// Source-bound correspondence kept with the detached transaction.
    #[must_use]
    pub fn mapping(&self) -> SourceMapView<'_> {
        SourceMapView {
            source: &self.source,
            pieces: &self.pieces,
            inserted: &self.inserted,
            candidate_len: self.candidate.len(),
        }
    }
}

fn validate_operands(source: &SourceText, edits: &[Edit<'_>]) -> Result<(), EditError> {
    let mut previous: Option<Span> = None;
    for edit in edits {
        if !std::ptr::eq(source, edit.target.source) {
            return Err(EditError::ForeignSource {
                span: edit.target.span,
            });
        }
        let current = edit.target.span;
        if let Some(previous) = previous {
            let strictly_ordered = previous.start() < current.start();
            let disjoint = previous.end() <= current.start();
            if !(strictly_ordered && disjoint) {
                return Err(EditError::ConflictingTargets { previous, current });
            }
        }
        previous = Some(current);
        for fragment in &edit.fragments {
            if let Fragment::Retain(slice) = fragment
                && !std::ptr::eq(source, slice.source)
            {
                return Err(EditError::ForeignSource { span: slice.span });
            }
        }
    }
    Ok(())
}

fn emit_retained(
    source: &SourceText,
    original: Span,
    moved: bool,
    candidate: &mut String,
    pieces: &mut Vec<MappedPiece>,
) {
    if original.is_empty() {
        return;
    }
    let start = candidate.len();
    candidate.push_str(&source.text[original.as_range()]);
    let destination = Span::new(start, candidate.len());
    let kind = if moved {
        MappingKind::Relocated {
            candidate: destination,
        }
    } else {
        MappingKind::Preserved {
            candidate: destination,
        }
    };
    pieces.push(MappedPiece { original, kind });
}

fn emit_changed(start: usize, end: usize, replacement: Span, pieces: &mut Vec<MappedPiece>) {
    if start >= end {
        return;
    }
    let kind = if replacement.is_empty() {
        MappingKind::Deleted
    } else {
        MappingKind::Replaced {
            candidate: replacement,
        }
    };
    pieces.push(MappedPiece {
        original: Span::new(start, end),
        kind,
    });
}

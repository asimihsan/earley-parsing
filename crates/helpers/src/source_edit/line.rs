// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Physical lines and exact line-ending spelling for source-preserving edits.

use earley_parsing_core::Span;

/// Exact spelling of one physical source line ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalLineEnding {
    /// One LF byte.
    Lf,
    /// A CR followed by LF.
    CrLf,
    /// One CR byte.
    Cr,
}

impl PhysicalLineEnding {
    /// Exact bytes represented by this physical line ending.
    #[must_use]
    pub const fn spelling(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }
}

/// One physical source line, including its optional terminator in `full_span`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalLine {
    content_span: Span,
    full_span: Span,
    ending: Option<PhysicalLineEnding>,
}

impl PhysicalLine {
    /// Source bytes before the physical line ending.
    #[must_use]
    pub const fn content_span(self) -> Span {
        self.content_span
    }

    /// Source bytes including the line ending when present.
    #[must_use]
    pub const fn full_span(self) -> Span {
        self.full_span
    }

    /// Line-ending spelling, if this is not the final unterminated line.
    #[must_use]
    pub const fn ending(self) -> Option<PhysicalLineEnding> {
        self.ending
    }
}

/// A physical line-ending policy cannot be chosen without changing source bytes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LineEndingError {
    /// A bare CR has no supported insertion spelling in the initial editor.
    #[error("bare carriage return at {at} is unsupported for line edits")]
    BareCarriageReturn {
        /// Exact source interval of the CR byte.
        at: Span,
    },
    /// Existing physical lines use different line-ending spellings.
    #[error("mixed line endings: {first_kind:?} at {first}, {conflicting_kind:?} at {conflicting}")]
    Mixed {
        /// First observed line-ending interval.
        first: Span,
        /// First observed line-ending kind.
        first_kind: PhysicalLineEnding,
        /// Conflicting line-ending interval.
        conflicting: Span,
        /// Conflicting line-ending kind.
        conflicting_kind: PhysicalLineEnding,
    },
}

pub(super) fn physical_lines(text: &str) -> Vec<PhysicalLine> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut cursor = 0;
    while cursor < bytes.len() {
        let ending = match bytes[cursor] {
            b'\n' => Some((PhysicalLineEnding::Lf, 1)),
            b'\r' if bytes.get(cursor + 1) == Some(&b'\n') => Some((PhysicalLineEnding::CrLf, 2)),
            b'\r' => Some((PhysicalLineEnding::Cr, 1)),
            _ => None,
        };
        if let Some((ending, width)) = ending {
            lines.push(PhysicalLine {
                content_span: Span::new(start, cursor),
                full_span: Span::new(start, cursor + width),
                ending: Some(ending),
            });
            cursor += width;
            start = cursor;
        } else {
            cursor += 1;
        }
    }
    lines.push(PhysicalLine {
        content_span: Span::new(start, bytes.len()),
        full_span: Span::new(start, bytes.len()),
        ending: None,
    });
    lines
}

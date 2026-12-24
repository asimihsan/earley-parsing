// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Lexical roles used by source-preserving editors.

/// A token's source-layout role, independent of whether parsing skips it.
///
/// A physical newline may be a significant grammar terminal, while a line
/// comment may be skipped. Attachment to an adjacent declaration is a separate
/// language decision; this role only records what the shared lexer recognized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceRole {
    /// A scanner that can span both horizontal whitespace and line breaks.
    Whitespace,
    /// Spaces or tabs without a physical line break.
    HorizontalWhitespace,
    /// One physical line break (LF, CRLF or CR).
    PhysicalNewline,
    /// A comment ending before the next physical line break.
    LineComment,
    /// A delimited comment that may contain physical line breaks.
    BlockComment,
    /// A logical continuation across a physical line break.
    LineContinuation,
}

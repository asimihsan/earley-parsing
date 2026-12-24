// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Language-selected trivia attachment on parser-owned physical lines.

use super::{EditError, LexicalPiece, SourceLayout, SourceSlice};
use crate::local_lexing::SourceRole;
use earley_parsing_core::{Span, TokenKind};

/// A language's decision about one non-whitespace piece after a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailingTriviaDecision {
    /// The piece belongs to the statement and moves with it.
    Attach,
    /// Ownership cannot be established safely.
    Ambiguous,
    /// The piece is neighboring syntax, not attached trivia.
    Packed,
}

/// The lexer classifies source roles; the language decides attachment.
pub trait TrailingTriviaPolicy<K: TokenKind> {
    /// Classify one piece after a statement on the same physical line.
    fn classify(&self, piece: LexicalPiece<K>) -> TrailingTriviaDecision;
}

/// One statement isolated on a physical line with its language-owned suffix.
#[derive(Debug, Clone, Copy)]
pub struct AttachedStatementLine<'a> {
    full_line: SourceSlice<'a>,
    indent: SourceSlice<'a>,
    statement: SourceSlice<'a>,
    trailing: SourceSlice<'a>,
    attached_comment: Option<Span>,
}

impl<'a> AttachedStatementLine<'a> {
    /// Full original physical line, including its terminator when present.
    #[must_use]
    pub const fn full_line(self) -> SourceSlice<'a> {
        self.full_line
    }

    /// Original indentation, which a relocation may replace.
    #[must_use]
    pub const fn indent(self) -> SourceSlice<'a> {
        self.indent
    }

    /// Exact parser-produced statement bytes.
    #[must_use]
    pub const fn statement(self) -> SourceSlice<'a> {
        self.statement
    }

    /// Whitespace and any attached comment after the statement.
    #[must_use]
    pub const fn trailing(self) -> SourceSlice<'a> {
        self.trailing
    }

    /// Exact comment interval if the language attached one.
    #[must_use]
    pub const fn attached_comment(self) -> Option<Span> {
        self.attached_comment
    }
}

/// Why one source line cannot be moved as a statement with attached trivia.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LineAttachmentError<K: TokenKind> {
    /// The supplied interval is empty.
    #[error("empty statement interval {statement} cannot own a source line")]
    EmptyStatement {
        /// Claimed parser interval.
        statement: Span,
    },
    /// A source interval is invalid or splits UTF-8.
    #[error("source interval for line attachment is invalid: {0}")]
    Edit(#[from] EditError),
    /// The source layout has no line at the claimed position.
    #[error("cannot locate statement line: {0}")]
    Layout(#[from] super::LayoutError<K>),
    /// The parser's statement crosses a physical line ending.
    #[error("statement {statement} crosses line ending {first_ending}")]
    Multiline {
        /// Complete parser statement interval.
        statement: Span,
        /// First physical ending inside it.
        first_ending: Span,
    },
    /// The statement shares its physical line with other syntax.
    #[error("statement {statement} shares a line with source {unexpected}")]
    Packed {
        /// Complete parser statement interval.
        statement: Span,
        /// First unowned source interval.
        unexpected: Span,
    },
    /// The language cannot prove whether trailing trivia belongs to the statement.
    #[error("statement {statement} has ambiguous trailing trivia {trivia}")]
    Ambiguous {
        /// Complete parser statement interval.
        statement: Span,
        /// Ambiguous source interval.
        trivia: Span,
    },
}

impl<K: TokenKind> SourceLayout<K> {
    /// Resolve a parser statement to its physical line and language-owned suffix.
    ///
    /// Leading standalone comments and blank lines are never included. The
    /// lexical pieces come from the parser's registered scanners; only the
    /// supplied language policy can attach a non-whitespace piece.
    ///
    /// # Errors
    /// Refuses multiline, packed, invalid or ambiguously attached source.
    pub fn attached_statement_line(
        &self,
        statement: Span,
        policy: &impl TrailingTriviaPolicy<K>,
    ) -> Result<AttachedStatementLine<'_>, LineAttachmentError<K>> {
        if statement.is_empty() {
            return Err(LineAttachmentError::EmptyStatement { statement });
        }
        let source = self.source();
        let statement_slice = source.slice(statement.as_range())?;
        let line = self.line_at(statement.start())?;
        if statement.end() > line.content_span().end() {
            return Err(LineAttachmentError::Multiline {
                statement,
                first_ending: Span::new(line.content_span().end(), line.full_span().end()),
            });
        }
        let indent_span = Span::new(line.content_span().start(), statement.start());
        if !self.is_role_covered(indent_span, SourceRole::HorizontalWhitespace)? {
            return Err(LineAttachmentError::Packed {
                statement,
                unexpected: indent_span,
            });
        }
        let mut cursor = statement.end();
        let mut attached_comment = None;
        for piece in self.pieces() {
            let span = piece.span();
            if span.end() <= cursor || span.start() >= line.content_span().end() {
                continue;
            }
            if span.start() != cursor || span.end() > line.content_span().end() {
                return Err(LineAttachmentError::Packed {
                    statement,
                    unexpected: span,
                });
            }
            if piece.role() == Some(SourceRole::HorizontalWhitespace) {
                cursor = span.end();
                continue;
            }
            match policy.classify(*piece) {
                TrailingTriviaDecision::Attach if attached_comment.is_none() => {
                    attached_comment = Some(span);
                    cursor = span.end();
                }
                TrailingTriviaDecision::Ambiguous => {
                    return Err(LineAttachmentError::Ambiguous {
                        statement,
                        trivia: span,
                    });
                }
                TrailingTriviaDecision::Attach | TrailingTriviaDecision::Packed => {
                    return Err(LineAttachmentError::Packed {
                        statement,
                        unexpected: span,
                    });
                }
            }
        }
        if cursor != line.content_span().end() {
            return Err(LineAttachmentError::Packed {
                statement,
                unexpected: Span::new(cursor, line.content_span().end()),
            });
        }
        Ok(AttachedStatementLine {
            full_line: source.slice(line.full_span().as_range())?,
            indent: source.slice(indent_span.as_range())?,
            statement: statement_slice,
            trailing: source.slice(statement.end()..line.content_span().end())?,
            attached_comment,
        })
    }
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Exact source layout from the selected CST and its registered trivia lexer.

use super::line::{LineEndingError, PhysicalLine, PhysicalLineEnding, physical_lines};
use super::{EditError, SourceText};
use crate::local_lexing::SourceRole;
use earley_parsing_core::Span;
use earley_parsing_core::TokenKind;
use earley_parsing_core::cst::CstNode;
use earley_parsing_core::grammar::Grammar;
use earley_parsing_core::local_lexing::{LexConfig, LexConfigError, Lexed, TerminalLex};

/// Where a lexical piece came from in the accepted parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LexicalOrigin {
    /// A terminal in the parser-selected concrete syntax tree.
    Grammar,
    /// Trivia skipped between selected terminals by the parser's lexer.
    SkippedTrivia,
}

/// One exact source interval, with a role from its registered scanner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LexicalPiece<K: TokenKind> {
    kind: K,
    span: Span,
    role: Option<SourceRole>,
    origin: LexicalOrigin,
}

impl<K: TokenKind> LexicalPiece<K> {
    /// Token kind used by the parser and lexer.
    #[must_use]
    pub const fn kind(self) -> K {
        self.kind
    }

    /// Exact original byte interval.
    #[must_use]
    pub const fn span(self) -> Span {
        self.span
    }

    /// Lexical role, when this kind was registered for source editing.
    #[must_use]
    pub const fn role(self) -> Option<SourceRole> {
        self.role
    }

    /// Whether the selected grammar consumed this token or skipped it.
    #[must_use]
    pub const fn origin(self) -> LexicalOrigin {
        self.origin
    }
}

/// An accepted text parse bound to its original bytes and lexical layout.
///
/// Selected CST terminals protect quoted literals from being rescanned as
/// comments. Gaps are covered by the same registered trivia scanners used by
/// parsing. Attachment of those trivia pieces to syntax remains a separate
/// language policy.
#[derive(Debug)]
pub struct SourceLayout<K: TokenKind> {
    source: SourceText,
    pieces: Vec<LexicalPiece<K>>,
    lines: Vec<PhysicalLine>,
}

impl<K: TokenKind> SourceLayout<K> {
    /// Build a source view from one selected text-mode CST and its lexer kit.
    ///
    /// # Errors
    /// Refuses missing/out-of-range/overlapping terminal spans, unregistered
    /// skipped trivia, invalid scanner output, or uncovered source bytes.
    /// Accepted CST and its exact grammar/configuration are required.
    pub fn from_cst(
        text: impl Into<String>,
        cst: &CstNode<K>,
        grammar: &Grammar<K>,
        lexer: &mut impl TerminalLex<K>,
        config: &LexConfig<K>,
        roles: &[(K, SourceRole)],
    ) -> Result<Self, LayoutError<K>> {
        let source = SourceText::new(text);
        let mut terminals = Vec::new();
        collect_terminals(cst, &mut terminals)?;
        terminals.sort_by_key(|(_, span, _)| span.start());
        let skipped_roles = skipped_roles(grammar, config, roles)?;
        let mut pieces = Vec::new();
        let mut cursor = 0;
        for (kind, span, lexeme) in terminals {
            let selected = source
                .slice(span.as_range())
                .map_err(|cause| LayoutError::InvalidTerminal { kind, span, cause })?;
            if selected.text() != lexeme {
                return Err(LayoutError::TerminalLexemeMismatch {
                    kind,
                    span,
                    parsed: lexeme,
                    observed: selected.text().to_owned(),
                });
            }
            if span.is_empty() || cursor > span.start() {
                return Err(LayoutError::OverlappingTerminal {
                    previous_end: cursor,
                    kind,
                    span,
                });
            }
            scan_gap(
                source.text(),
                Span::new(cursor, span.start()),
                lexer,
                &skipped_roles,
                &mut pieces,
            )?;
            pieces.push(LexicalPiece {
                kind,
                span,
                role: role_of(roles, kind),
                origin: LexicalOrigin::Grammar,
            });
            cursor = span.end();
        }
        scan_gap(
            source.text(),
            Span::new(cursor, source.text().len()),
            lexer,
            &skipped_roles,
            &mut pieces,
        )?;
        let lines = physical_lines(source.text());
        Ok(Self {
            source,
            pieces,
            lines,
        })
    }

    /// Exact original source used by the accepted CST.
    #[must_use]
    pub const fn source(&self) -> &SourceText {
        &self.source
    }

    /// Grammar terminals and skipped trivia in source order.
    #[must_use]
    pub fn pieces(&self) -> &[LexicalPiece<K>] {
        &self.pieces
    }

    /// Every physical line, including a final empty line after a terminator.
    #[must_use]
    pub fn lines(&self) -> &[PhysicalLine] {
        &self.lines
    }

    /// Resolve one line-ending spelling for an insertion or relocation.
    /// An unterminated or empty document defaults to LF.
    ///
    /// # Errors
    /// Refuses mixed endings and bare CR with exact source intervals.
    pub fn uniform_line_ending(&self) -> Result<PhysicalLineEnding, LineEndingError> {
        let mut first: Option<(PhysicalLineEnding, Span)> = None;
        for line in &self.lines {
            let Some(kind) = line.ending() else {
                continue;
            };
            let at = Span::new(line.content_span().end(), line.full_span().end());
            if kind == PhysicalLineEnding::Cr {
                return Err(LineEndingError::BareCarriageReturn { at });
            }
            if let Some((first_kind, first_at)) = first {
                if kind != first_kind {
                    return Err(LineEndingError::Mixed {
                        first: first_at,
                        first_kind,
                        conflicting: at,
                        conflicting_kind: kind,
                    });
                }
            } else {
                first = Some((kind, at));
            }
        }
        Ok(first.map_or(PhysicalLineEnding::Lf, |(kind, _)| kind))
    }

    /// Whether one source interval is completely covered by registered
    /// lexical pieces carrying the supplied role.
    ///
    /// # Errors
    /// Refuses invalid UTF-8 boundaries or out-of-range intervals.
    pub fn is_role_covered(&self, span: Span, role: SourceRole) -> Result<bool, EditError> {
        self.source.slice(span.as_range())?;
        let mut cursor = span.start();
        for piece in &self.pieces {
            if piece.span.end() <= cursor {
                continue;
            }
            if piece.span.start() >= span.end() {
                break;
            }
            if piece.span.start() > cursor || piece.role != Some(role) {
                return Ok(false);
            }
            cursor = piece.span.end().min(span.end());
        }
        Ok(cursor == span.end())
    }

    /// Locate a byte boundary's physical line without a consumer line scan.
    ///
    /// # Errors
    /// Refuses offsets outside this source or inside a UTF-8 code point.
    pub fn line_at(&self, offset: usize) -> Result<PhysicalLine, LayoutError<K>> {
        self.source
            .slice(offset..offset)
            .map_err(|cause| LayoutError::InvalidLineOffset { offset, cause })?;
        let index = self
            .lines
            .partition_point(|line| line.full_span().end() <= offset);
        Ok(self.lines[index.min(self.lines.len() - 1)])
    }
}

/// Failure to bind an accepted CST to complete, unambiguous source layout.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError<K: TokenKind> {
    /// A terminal had no source-byte coordinates.
    #[error("terminal {kind} at parser span {input_span} has no source span")]
    MissingSourceSpan {
        /// Selected terminal kind.
        kind: K,
        /// Its parser coordinate interval.
        input_span: Span,
    },
    /// Text-mode CST extraction did not retain a terminal's exact lexeme.
    #[error("terminal {kind} at parser span {input_span} has no lexeme")]
    MissingTerminalLexeme {
        /// Selected terminal kind.
        kind: K,
        /// Its parser coordinate interval.
        input_span: Span,
    },
    /// A CST terminal was produced from different source text.
    #[error("terminal {kind} at {span} does not match the retained source")]
    TerminalLexemeMismatch {
        /// Selected terminal kind.
        kind: K,
        /// Claimed source interval.
        span: Span,
        /// Lexeme retained in the parser-selected CST.
        parsed: String,
        /// Bytes at that interval in the supplied source.
        observed: String,
    },
    /// A terminal's source span is invalid for the retained UTF-8 text.
    #[error("terminal {kind} at {span} is invalid: {cause}")]
    InvalidTerminal {
        /// Selected terminal kind.
        kind: K,
        /// Claimed source interval.
        span: Span,
        /// Range validation failure.
        cause: EditError,
    },
    /// Terminals overlap or one has no consumed bytes.
    #[error("terminal {kind} at {span} overlaps a previous end {previous_end}")]
    OverlappingTerminal {
        /// End of the previously accepted terminal.
        previous_end: usize,
        /// Current terminal kind.
        kind: K,
        /// Current terminal source interval.
        span: Span,
    },
    /// A parser-skipped kind has no source classification.
    #[error("skipped trivia kind {kind} lacks a source role")]
    UnregisteredTriviaRole {
        /// Parser-skipped token kind lacking a source role.
        kind: K,
    },
    /// The supplied grammar/lexer configuration differs from the accepted parse.
    #[error("source layout lexical configuration is invalid: {0}")]
    InvalidLexConfig(#[from] LexConfigError<K>),
    /// The lexer did not account for all bytes between selected terminals.
    #[error("source gap {gap} is unclassified at byte {offset}; trivia kinds: {kinds:?}")]
    UnclassifiedGap {
        /// Gap between selected grammar terminals.
        gap: Span,
        /// First source byte no scanner recognized.
        offset: usize,
        /// Parser-skipped kinds offered to the lexer.
        kinds: Vec<K>,
    },
    /// A scanner returned a token outside its accepted gap or at an invalid boundary.
    #[error("trivia scanner {kind} returned {start}..{end} outside gap {gap}")]
    InvalidTriviaToken {
        /// Scanner kind that returned an invalid interval.
        kind: K,
        /// Candidate start byte.
        start: usize,
        /// Candidate end byte.
        end: usize,
        /// Accepted gap boundary.
        gap: Span,
    },
    /// The caller requested a line outside the bound source.
    #[error("physical line offset {offset} is invalid: {cause}")]
    InvalidLineOffset {
        /// Requested byte offset.
        offset: usize,
        /// UTF-8 range validation failure.
        cause: EditError,
    },
}

fn collect_terminals<K: TokenKind>(
    cst: &CstNode<K>,
    out: &mut Vec<(K, Span, String)>,
) -> Result<(), LayoutError<K>> {
    match cst {
        CstNode::Terminal {
            kind,
            input_span,
            source_span,
            lexeme,
            ..
        } => out.push((
            *kind,
            source_span.ok_or(LayoutError::MissingSourceSpan {
                kind: *kind,
                input_span: *input_span,
            })?,
            lexeme.clone().ok_or(LayoutError::MissingTerminalLexeme {
                kind: *kind,
                input_span: *input_span,
            })?,
        )),
        CstNode::NonTerminal { children, .. } | CstNode::Hidden { children, .. } => {
            for child in children {
                collect_terminals(child, out)?;
            }
        }
        CstNode::Epsilon { .. } => {}
    }
    Ok(())
}

fn role_of<K: TokenKind>(roles: &[(K, SourceRole)], kind: K) -> Option<SourceRole> {
    roles
        .iter()
        .find(|(entry, _)| *entry == kind)
        .map(|(_, role)| *role)
}

fn skipped_roles<K: TokenKind>(
    grammar: &Grammar<K>,
    config: &LexConfig<K>,
    roles: &[(K, SourceRole)],
) -> Result<Vec<(K, SourceRole)>, LayoutError<K>> {
    config
        .canonical_trivia_precedence(grammar)?
        .iter()
        .map(|kind| {
            role_of(roles, *kind)
                .map(|role| (*kind, role))
                .ok_or(LayoutError::UnregisteredTriviaRole { kind: *kind })
        })
        .collect()
}

fn scan_gap<K: TokenKind>(
    text: &str,
    gap: Span,
    lexer: &mut impl TerminalLex<K>,
    roles: &[(K, SourceRole)],
    out: &mut Vec<LexicalPiece<K>>,
) -> Result<(), LayoutError<K>> {
    let mut cursor = gap.start();
    let mut offered: Vec<Lexed<K>> = Vec::new();
    while cursor < gap.end() {
        let mut best_end = cursor;
        let mut best = None;
        for &(kind, role) in roles {
            offered.clear();
            lexer.lex_at(&kind, text, cursor, &mut offered);
            for token in &offered {
                if token.kind != kind
                    || token.end <= cursor
                    || token.end > gap.end()
                    || !text.is_char_boundary(token.end)
                {
                    return Err(LayoutError::InvalidTriviaToken {
                        kind,
                        start: cursor,
                        end: token.end,
                        gap,
                    });
                }
                if token.end > best_end {
                    best_end = token.end;
                    best = Some((kind, role));
                }
            }
        }
        let Some((kind, role)) = best else {
            return Err(LayoutError::UnclassifiedGap {
                gap,
                offset: cursor,
                kinds: roles.iter().map(|(kind, _)| *kind).collect(),
            });
        };
        out.push(LexicalPiece {
            kind,
            span: Span::new(cursor, best_end),
            role: Some(role),
            origin: LexicalOrigin::SkippedTrivia,
        });
        cursor = best_end;
    }
    Ok(())
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use std::error::Error;
use std::fmt;

/// Errors that can occur while lexing with the v3 subset lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexV3Error {
    /// Encountered an unsupported byte in the input.
    UnexpectedByte {
        /// Byte offset where the error occurred.
        byte_idx: usize,
        /// The unexpected byte value.
        byte: u8,
    },
    /// Found an unterminated `/* ... */` block comment.
    UnterminatedBlockComment {
        /// Byte offset where the block comment started (`/` of `/*`).
        start: usize,
    },
    /// Found a string literal missing its closing delimiter.
    UnterminatedString {
        /// Byte offset where the string started (first `"` of the delimiter).
        start: usize,
    },
    /// Encountered a `"` string containing a newline (out-of-scope for non-multiline strings).
    UnterminatedStringByNewline {
        /// Byte offset where the string started (`"`).
        start: usize,
    },
    /// Encountered an unknown `\X` escape inside a string literal.
    InvalidStringEscape {
        /// Byte offset where the escape (`\\`) started.
        escape_start: usize,
        /// The byte immediately after the `\\` (if present).
        byte: u8,
    },
    /// Encountered a `\u{...}` escape with non-hex digits.
    InvalidUnicodeEscape {
        /// Byte offset of the first invalid character inside the `{...}` body.
        byte_idx: usize,
        /// The invalid byte.
        byte: u8,
    },
    /// Encountered a `\u{...` escape without a terminating `}`.
    UnterminatedUnicodeEscape {
        /// Byte offset where the escape (`\\`) started.
        escape_start: usize,
    },
    /// Found a token span that is not aligned to UTF-8 character boundaries.
    NonCharBoundarySpan {
        /// Byte offset where slicing would begin.
        start: usize,
        /// Byte offset where slicing would end.
        end: usize,
    },
}

impl fmt::Display for LexV3Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedByte { byte_idx, byte } => {
                write!(f, "unexpected byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedBlockComment { start } => {
                write!(f, "unterminated block comment starting at {start}")
            }
            Self::UnterminatedString { start } => write!(f, "unterminated string at {start}"),
            Self::UnterminatedStringByNewline { start } => {
                write!(f, "string started at {start} contains a newline")
            }
            Self::InvalidStringEscape { escape_start, byte } => {
                write!(f, "invalid string escape \\0x{byte:02x} at {escape_start}")
            }
            Self::InvalidUnicodeEscape { byte_idx, byte } => {
                write!(f, "invalid unicode escape byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedUnicodeEscape { escape_start } => {
                write!(f, "unterminated unicode escape at {escape_start}")
            }
            Self::NonCharBoundarySpan { start, end } => {
                write!(f, "non-char-boundary span [{start},{end})")
            }
        }
    }
}

impl Error for LexV3Error {}

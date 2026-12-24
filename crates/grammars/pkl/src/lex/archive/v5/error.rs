// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(missing_docs)]

use std::error::Error;
use std::fmt;

/// Errors that can occur while lexing with the v5 subset lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexV5Error {
    UnexpectedByte { byte_idx: usize, byte: u8 },
    UnterminatedBlockComment { start: usize },
    NonCharBoundarySpan { start: usize, end: usize },
    UnterminatedStringByNewline { start: usize },
    UnterminatedString { start: usize },
    UnterminatedInterpolation { start: usize },
    InvalidStringEscape { escape_start: usize, byte: u8 },
    InvalidUnicodeEscape { byte_idx: usize, byte: u8 },
    UnterminatedUnicodeEscape { escape_start: usize },
}

impl fmt::Display for LexV5Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedByte { byte_idx, byte } => {
                write!(f, "unexpected byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedBlockComment { start } => {
                write!(f, "unterminated block comment starting at {start}")
            }
            Self::NonCharBoundarySpan { start, end } => {
                write!(f, "non-char-boundary span [{start},{end})")
            }
            Self::UnterminatedStringByNewline { start } => {
                write!(f, "unterminated string starting at {start} (newline)")
            }
            Self::UnterminatedString { start } => {
                write!(f, "unterminated string starting at {start}")
            }
            Self::UnterminatedInterpolation { start } => {
                write!(f, "unterminated interpolation starting at {start}")
            }
            Self::InvalidStringEscape { escape_start, byte } => {
                write!(
                    f,
                    "invalid string escape starting at {escape_start}: 0x{byte:02x}"
                )
            }
            Self::InvalidUnicodeEscape { byte_idx, byte } => {
                write!(f, "invalid unicode escape byte 0x{byte:02x} at {byte_idx}")
            }
            Self::UnterminatedUnicodeEscape { escape_start } => {
                write!(f, "unterminated unicode escape starting at {escape_start}")
            }
        }
    }
}

impl Error for LexV5Error {}

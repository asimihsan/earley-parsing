// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Token kinds used by the Pkl grammar after lowering gap metadata.
//!
//! Pkl’s syntax has a handful of “same-line” constraints (no newline/semicolon
//! between tokens). The core Earley parser operates over token **kinds** only,
//! so we lower gap metadata into parsing using **token-kind splitting**:
//! a preprocessing pass maps `(base_kind, gap)` to a derived [`PklParseTok`].

use crate::PklTok;
use std::fmt;

/// Derived token kinds used for parsing after applying gap-aware splitting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PklParseTok {
    /// Base token kind (no split applied).
    Base(PklTok),

    /// `(` that is allowed only when it is on the same line as the previous
    /// significant token (call/constrained-type contexts).
    LParenSameLine,
    /// `(` that occurs after a newline or semicolon boundary.
    LParenAfterBreak,

    /// `[` that is allowed only when it is on the same line as the previous
    /// significant token (subscript/member-predicate contexts).
    LBrackSameLine,
    /// `[` that occurs after a newline or semicolon boundary.
    LBrackAfterBreak,

    /// `-` that may be treated as a binary operator (same-line eligible).
    MinusBinaryEligible,
    /// `-` that must be treated as unary-only due to a preceding newline or
    /// semicolon boundary.
    MinusUnaryOnly,
}

impl PklParseTok {
    /// Return the base (upstream-aligned) token kind associated with this parse
    /// token kind.
    #[must_use]
    pub const fn base_kind(self) -> PklTok {
        match self {
            Self::Base(kind) => kind,
            Self::LParenSameLine | Self::LParenAfterBreak => PklTok::LParen,
            Self::LBrackSameLine | Self::LBrackAfterBreak => PklTok::LBrack,
            Self::MinusBinaryEligible | Self::MinusUnaryOnly => PklTok::Minus,
        }
    }
}

impl From<PklTok> for PklParseTok {
    fn from(value: PklTok) -> Self {
        Self::Base(value)
    }
}

impl fmt::Display for PklParseTok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Base(kind) => kind.text(),
            Self::LParenSameLine => "lparen_same_line",
            Self::LParenAfterBreak => "lparen_after_break",
            Self::LBrackSameLine => "lbrack_same_line",
            Self::LBrackAfterBreak => "lbrack_after_break",
            Self::MinusBinaryEligible => "minus_binary_eligible",
            Self::MinusUnaryOnly => "minus_unary_only",
        };
        write!(f, "{label}")
    }
}

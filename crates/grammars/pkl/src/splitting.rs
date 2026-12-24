// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Gap-aware token-kind splitting.
//!
//! This module lowers gap constraints into token-kind distinctions:
//! we keep upstream-like gap metadata in [`crate::GapInfo`], then map it into
//! parsing by rewriting each token’s `parse_kind`.
//!
//! Why split token kinds?
//! - The core parser is a pure CFG over token kinds; it cannot consult per-token
//!   metadata during parsing.
//! - Inserting synthetic "gap terminals" would make CST output noisy.
//! - Splitting a *small, explicit set* of tokens keeps the CST clean while
//!   still making same-line constraints enforceable in a CFG.
//!
//! Tokens split in v0:
//! - `LPAREN` → `LParenSameLine` / `LParenAfterBreak` (call / constrained-type).
//! - `LBRACK` → `LBrackSameLine` / `LBrackAfterBreak` (subscript / predicates).
//! - `MINUS`  → `MinusBinaryEligible` / `MinusUnaryOnly` (binary vs unary `-`).

use crate::FullToken;
use crate::GapInfo;
use crate::PklParseTok;
use crate::PklTok;
use earley_parsing_helpers::lex::is_same_line_without_semicolon;

/// Compute the derived parse token kind for `base_kind`, given the gap metadata
/// relative to the previous significant token.
#[must_use]
pub const fn split_kind(base_kind: PklTok, gap: GapInfo) -> PklParseTok {
    match base_kind {
        PklTok::LParen => {
            if is_same_line_without_semicolon(gap) {
                PklParseTok::LParenSameLine
            } else {
                PklParseTok::LParenAfterBreak
            }
        }
        PklTok::LBrack => {
            if is_same_line_without_semicolon(gap) {
                PklParseTok::LBrackSameLine
            } else {
                PklParseTok::LBrackAfterBreak
            }
        }
        PklTok::Minus => {
            if is_same_line_without_semicolon(gap) {
                PklParseTok::MinusBinaryEligible
            } else {
                PklParseTok::MinusUnaryOnly
            }
        }
        other => PklParseTok::Base(other),
    }
}

/// Apply kind splitting in-place to a `FullToken` sequence.
///
/// This is expected to be called after a lexer constructs `FullToken` values
/// with correct [`GapInfo`] and before feeding the resulting `parse_kind`s into
/// a CFG parser.
pub fn apply_kind_splitting(tokens: &mut [FullToken]) {
    for tok in tokens {
        tok.parse_kind = split_kind(tok.base_kind, tok.gap);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::{apply_kind_splitting, split_kind};
    use crate::{FullToken, GapInfo, PklParseTok, PklTok};
    use earley_parsing_core::Span;

    fn token(base_kind: PklTok, gap: GapInfo) -> FullToken {
        FullToken::new_without_lexeme(base_kind, Span::new(0, 0), gap)
    }

    #[test]
    fn minus_splitting_matches_same_line_rule() {
        let same = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: false,
        };
        let newline = GapInfo {
            newlines_between: 1,
            preceded_by_semicolon: false,
        };
        let semicolon = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: true,
        };

        assert_eq!(
            split_kind(PklTok::Minus, same),
            PklParseTok::MinusBinaryEligible
        );
        assert_eq!(
            split_kind(PklTok::Minus, newline),
            PklParseTok::MinusUnaryOnly
        );
        assert_eq!(
            split_kind(PklTok::Minus, semicolon),
            PklParseTok::MinusUnaryOnly
        );
    }

    #[test]
    fn lparen_and_lbrack_are_split_by_gap() {
        let same = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: false,
        };
        let break_ = GapInfo {
            newlines_between: 1,
            preceded_by_semicolon: false,
        };
        let semicolon = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: true,
        };

        assert_eq!(
            split_kind(PklTok::LParen, same),
            PklParseTok::LParenSameLine
        );
        assert_eq!(
            split_kind(PklTok::LParen, break_),
            PklParseTok::LParenAfterBreak
        );
        assert_eq!(
            split_kind(PklTok::LParen, semicolon),
            PklParseTok::LParenAfterBreak
        );
        assert_eq!(
            split_kind(PklTok::LBrack, same),
            PklParseTok::LBrackSameLine
        );
        assert_eq!(
            split_kind(PklTok::LBrack, break_),
            PklParseTok::LBrackAfterBreak
        );
        assert_eq!(
            split_kind(PklTok::LBrack, semicolon),
            PklParseTok::LBrackAfterBreak
        );
    }

    #[test]
    fn apply_kind_splitting_rewrites_parse_kind_in_place() {
        let same = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: false,
        };
        let break_ = GapInfo {
            newlines_between: 1,
            preceded_by_semicolon: false,
        };

        let mut tokens = vec![
            token(PklTok::Identifier, GapInfo::default()),
            token(PklTok::LParen, same),
            token(PklTok::Minus, break_),
        ];

        apply_kind_splitting(&mut tokens);

        assert_eq!(tokens[0].parse_kind, PklParseTok::Base(PklTok::Identifier));
        assert_eq!(tokens[1].parse_kind, PklParseTok::LParenSameLine);
        assert_eq!(tokens[2].parse_kind, PklParseTok::MinusUnaryOnly);
    }

    #[test]
    fn end_to_end_minimal_grammar_can_enforce_same_line_calls_and_subscripts() {
        use earley_parsing_core::grammar::Symbol;
        use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};

        let same = GapInfo {
            newlines_between: 0,
            preceded_by_semicolon: false,
        };
        let break_ = GapInfo {
            newlines_between: 1,
            preceded_by_semicolon: false,
        };

        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        builder
            .rule(s)
            .rhs([
                Symbol::T(PklParseTok::Base(PklTok::Identifier)),
                Symbol::T(PklParseTok::LParenSameLine),
                Symbol::T(PklParseTok::Base(PklTok::RParen)),
            ])
            .alt([
                Symbol::T(PklParseTok::Base(PklTok::Identifier)),
                Symbol::T(PklParseTok::LBrackSameLine),
                Symbol::T(PklParseTok::Base(PklTok::RBrack)),
            ]);

        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);
        let options = ParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();

        let mut tokens_ok = vec![
            token(PklTok::Identifier, GapInfo::default()),
            token(PklTok::LParen, same),
            token(PklTok::RParen, same),
        ];
        apply_kind_splitting(&mut tokens_ok);
        let lexed_ok: Vec<earley_parsing_core::LexToken<PklParseTok>> = tokens_ok
            .into_iter()
            .map(|t| earley_parsing_core::LexToken::new_without_lexeme(t.parse_kind, t.span))
            .collect();
        let ok = parser.parse(&lexed_ok, options);
        assert!(ok.accepted, "same-line call should be accepted");

        let mut tokens_bad = vec![
            token(PklTok::Identifier, GapInfo::default()),
            token(PklTok::LParen, break_),
            token(PklTok::RParen, same),
        ];
        apply_kind_splitting(&mut tokens_bad);
        let lexed_bad: Vec<earley_parsing_core::LexToken<PklParseTok>> = tokens_bad
            .into_iter()
            .map(|t| earley_parsing_core::LexToken::new_without_lexeme(t.parse_kind, t.span))
            .collect();
        let bad = parser.parse(&lexed_bad, options);
        assert!(
            !bad.accepted,
            "call with newline before '(' should be rejected by same-line grammar"
        );

        let mut tokens_ok = vec![
            token(PklTok::Identifier, GapInfo::default()),
            token(PklTok::LBrack, same),
            token(PklTok::RBrack, same),
        ];
        apply_kind_splitting(&mut tokens_ok);
        let lexed_ok: Vec<earley_parsing_core::LexToken<PklParseTok>> = tokens_ok
            .into_iter()
            .map(|t| earley_parsing_core::LexToken::new_without_lexeme(t.parse_kind, t.span))
            .collect();
        let ok = parser.parse(&lexed_ok, options);
        assert!(ok.accepted, "same-line subscript should be accepted");

        let mut tokens_bad = vec![
            token(PklTok::Identifier, GapInfo::default()),
            token(PklTok::LBrack, break_),
            token(PklTok::RBrack, same),
        ];
        apply_kind_splitting(&mut tokens_bad);
        let lexed_bad: Vec<earley_parsing_core::LexToken<PklParseTok>> = tokens_bad
            .into_iter()
            .map(|t| earley_parsing_core::LexToken::new_without_lexeme(t.parse_kind, t.span))
            .collect();
        let bad = parser.parse(&lexed_bad, options);
        assert!(
            !bad.accepted,
            "subscript with newline before '[' should be rejected by same-line grammar"
        );
    }
}

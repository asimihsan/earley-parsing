// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Table-driven helpers for implementing [`TerminalLex`].
//!
//! The core trait [`TerminalLex`] is intentionally low-level. For small token
//! sets, a hand-written `match` is fine; for larger languages it becomes a lot
//! of repetitive boilerplate.
//!
//! This module provides a small “table-driven” implementation that covers the
//! common cases:
//! - ASCII whitespace scanning
//! - single-byte literals (`{`, `}`, `,`, ...)
//! - fixed byte literals (`==`, `"""`, ...)
//! - delegated scanners (numbers/strings/idents) via function pointers
//!
//! This is intended primarily for ergonomics. Performance-sensitive lexers can
//! still hand-write a bespoke `TerminalLex` impl.

use earley_parsing_core::TokenKind;
use earley_parsing_core::hasher::HashMap;
use earley_parsing_core::local_lexing::{Lexed, TerminalLex};
use std::sync::Arc;

type BytesOptionScanner = fn(&[u8], usize) -> Option<usize>;
type BytesResultScanner = fn(&[u8], usize) -> Result<usize, usize>;
type StrOptionScanner = fn(&str, usize) -> Option<usize>;

#[derive(Clone, Copy, Debug)]
enum ScannerFn {
    Whitespace,
    SingleByte(u8),
    ByteLiteral(&'static [u8]),
    BytesOption(BytesOptionScanner),
    BytesResult(BytesResultScanner),
    StrOption(StrOptionScanner),
}

/// A table-driven [`TerminalLex`] implementation.
#[derive(Debug, Clone)]
pub struct TableTerminalLex<K>
where
    K: TokenKind,
{
    scanners: HashMap<K, ScannerFn>,
}

impl<K> Default for TableTerminalLex<K>
where
    K: TokenKind,
{
    fn default() -> Self {
        Self {
            scanners: HashMap::default(),
        }
    }
}

impl<K> TerminalLex<K> for TableTerminalLex<K>
where
    K: TokenKind,
{
    fn lex_at(&mut self, kind: &K, input: &str, start: usize, out: &mut Vec<Lexed<K>>) {
        if start > input.len() || !input.is_char_boundary(start) {
            return;
        }

        let bytes = input.as_bytes();

        if let Some(scanner) = self.scanners.get(kind).copied() {
            let end = match scanner {
                ScannerFn::Whitespace => {
                    let mut end = start;
                    while matches!(bytes.get(end), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                        end += 1;
                    }
                    (end > start).then_some(end)
                }
                ScannerFn::SingleByte(byte) => {
                    (bytes.get(start) == Some(&byte)).then_some(start + 1)
                }
                ScannerFn::ByteLiteral(literal) => {
                    let end = start.saturating_add(literal.len());
                    (end <= bytes.len() && &bytes[start..end] == literal).then_some(end)
                }
                ScannerFn::BytesOption(f) => f(bytes, start),
                ScannerFn::BytesResult(f) => f(bytes, start).ok(),
                ScannerFn::StrOption(f) => f(input, start),
            };
            if let Some(end) = end
                && end >= start
            {
                out.push(Lexed { kind: *kind, end });
            }
        }
    }
}

/// Builder for [`TableTerminalLex`].
#[derive(Debug, Clone)]
pub struct TableTerminalLexBuilder<K>
where
    K: TokenKind,
{
    lexer: TableTerminalLex<K>,
    registrations: Vec<K>,
    lineage: Arc<()>,
}

impl<K> Default for TableTerminalLexBuilder<K>
where
    K: TokenKind,
{
    fn default() -> Self {
        Self {
            lexer: TableTerminalLex::default(),
            registrations: Vec::new(),
            lineage: Arc::new(()),
        }
    }
}

impl<K> TableTerminalLexBuilder<K>
where
    K: TokenKind,
{
    /// Start building a new table-driven lexer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure `kind` to scan runs of ASCII whitespace: ` \t\r\n`.
    #[must_use]
    pub fn whitespace(mut self, kind: K) -> Self {
        self.lexer.scanners.insert(kind, ScannerFn::Whitespace);
        self.registrations.push(kind);
        self
    }

    /// Register a single-byte literal terminal.
    #[must_use]
    pub fn single_byte(mut self, kind: K, byte: u8) -> Self {
        self.lexer
            .scanners
            .insert(kind, ScannerFn::SingleByte(byte));
        self.registrations.push(kind);
        self
    }

    /// Register multiple single-byte literal terminals.
    #[must_use]
    pub fn single_bytes(mut self, entries: impl IntoIterator<Item = (K, u8)>) -> Self {
        for (kind, byte) in entries {
            self.lexer
                .scanners
                .insert(kind, ScannerFn::SingleByte(byte));
            self.registrations.push(kind);
        }
        self
    }

    /// Register a fixed byte literal terminal (multi-byte).
    #[must_use]
    pub fn byte_literal(mut self, kind: K, literal: &'static [u8]) -> Self {
        self.lexer
            .scanners
            .insert(kind, ScannerFn::ByteLiteral(literal));
        self.registrations.push(kind);
        self
    }

    /// Register multiple fixed byte literal terminals.
    #[must_use]
    pub fn byte_literals(mut self, entries: impl IntoIterator<Item = (K, &'static [u8])>) -> Self {
        for (kind, literal) in entries {
            self.lexer
                .scanners
                .insert(kind, ScannerFn::ByteLiteral(literal));
            self.registrations.push(kind);
        }
        self
    }

    /// Register a delegated scanner operating on raw bytes.
    #[must_use]
    pub fn scanner_bytes_option(mut self, kind: K, scanner: BytesOptionScanner) -> Self {
        self.lexer
            .scanners
            .insert(kind, ScannerFn::BytesOption(scanner));
        self.registrations.push(kind);
        self
    }

    /// Register a delegated scanner operating on raw bytes that returns a `Result`.
    #[must_use]
    pub fn scanner_bytes_result(mut self, kind: K, scanner: BytesResultScanner) -> Self {
        self.lexer
            .scanners
            .insert(kind, ScannerFn::BytesResult(scanner));
        self.registrations.push(kind);
        self
    }

    /// Register a delegated scanner operating on the UTF-8 input string.
    #[must_use]
    pub fn scanner_str_option(mut self, kind: K, scanner: StrOptionScanner) -> Self {
        self.lexer
            .scanners
            .insert(kind, ScannerFn::StrOption(scanner));
        self.registrations.push(kind);
        self
    }

    /// Registration events let the enclosing kit invalidate roles after raw
    /// scanner overrides, without a second scanner inventory.
    pub(crate) fn registrations(&self) -> &[K] {
        &self.registrations
    }

    /// Whether a returned builder descends from the supplied builder.
    pub(crate) fn same_lineage(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.lineage, &other.lineage)
    }

    /// Finish building and return the lexer.
    #[must_use]
    pub fn build(self) -> TableTerminalLex<K> {
        self.lexer
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::TableTerminalLexBuilder;
    use earley_parsing_core::local_lexing::{Lexed, TerminalLex};
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        Ws,
        Eq,
        EqEq,
        EqEqEq,
        Digits,
        UnicodeIdent,
    }

    impl fmt::Display for Tok {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{self:?}")
        }
    }

    fn scan_digits(bytes: &[u8], start: usize) -> Option<usize> {
        let mut end = start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        (end > start).then_some(end)
    }

    fn scan_digits_result(bytes: &[u8], start: usize) -> Result<usize, usize> {
        scan_digits(bytes, start).ok_or_else(|| start.saturating_add(1))
    }

    fn scan_unicode_ident(input: &str, start: usize) -> Option<usize> {
        let mut end = start;
        for ch in input[start..].chars() {
            if ch.is_alphabetic() {
                end += ch.len_utf8();
            } else {
                break;
            }
        }
        (end > start).then_some(end)
    }

    #[test]
    fn later_registration_replaces_an_earlier_scanner_of_another_form() {
        let mut lexer = TableTerminalLexBuilder::new()
            .whitespace(Tok::Ws)
            .single_byte(Tok::Ws, b'#')
            .build();
        let mut out = Vec::new();
        lexer.lex_at(&Tok::Ws, " ", 0, &mut out);
        assert_eq!(out, [] as [earley_parsing_core::Lexed<Tok>; 0]);
        lexer.lex_at(&Tok::Ws, "#", 0, &mut out);
        assert_eq!(
            out,
            vec![Lexed {
                kind: Tok::Ws,
                end: 1
            }]
        );
    }

    #[test]
    fn matches_whitespace_runs() {
        let mut lexer = TableTerminalLexBuilder::new().whitespace(Tok::Ws).build();

        let mut out = Vec::new();
        lexer.lex_at(&Tok::Ws, " \t\r\nx", 0, &mut out);
        assert_eq!(
            out,
            vec![Lexed {
                kind: Tok::Ws,
                end: 4
            }]
        );
    }

    #[test]
    fn matches_single_and_multi_byte_literals() {
        let mut lexer = TableTerminalLexBuilder::new()
            .single_byte(Tok::Eq, b'=')
            .byte_literal(Tok::EqEq, b"==")
            .byte_literal(Tok::EqEqEq, b"===")
            .build();

        let input = "===x";
        let mut out = Vec::new();
        lexer.lex_at(&Tok::Eq, input, 0, &mut out);
        lexer.lex_at(&Tok::EqEq, input, 0, &mut out);
        lexer.lex_at(&Tok::EqEqEq, input, 0, &mut out);
        assert_eq!(
            out,
            vec![
                Lexed {
                    kind: Tok::Eq,
                    end: 1
                },
                Lexed {
                    kind: Tok::EqEq,
                    end: 2
                },
                Lexed {
                    kind: Tok::EqEqEq,
                    end: 3
                }
            ]
        );
    }

    #[test]
    fn integrates_delegated_scanners() {
        let mut lexer = TableTerminalLexBuilder::new()
            .scanner_bytes_option(Tok::Digits, scan_digits)
            .scanner_bytes_result(Tok::EqEq, scan_digits_result)
            .scanner_str_option(Tok::UnicodeIdent, scan_unicode_ident)
            .build();

        let mut out = Vec::new();
        lexer.lex_at(&Tok::Digits, "123x", 0, &mut out);
        lexer.lex_at(&Tok::Digits, "x", 0, &mut out);
        lexer.lex_at(&Tok::EqEq, "456x", 0, &mut out);
        lexer.lex_at(&Tok::UnicodeIdent, "πx", 0, &mut out);

        assert_eq!(
            out,
            vec![
                Lexed {
                    kind: Tok::Digits,
                    end: 3
                },
                Lexed {
                    kind: Tok::EqEq,
                    end: 3
                },
                Lexed {
                    kind: Tok::UnicodeIdent,
                    end: "πx".len()
                }
            ]
        );
    }
}

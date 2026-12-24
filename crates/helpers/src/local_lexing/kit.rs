// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Small “kit” helpers for text-mode local lexing.
//!
//! In text mode, language authors typically need to define both:
//! - a [`TerminalLex`] implementation, and
//! - a [`LexConfig`] configuration (cohorts, priorities, trivia).
//!
//! Both are already supported individually via:
//! - [`TableTerminalLexBuilder`]
//! - [`LexConfigBuilder`]
//!
//! This module provides a small wrapper that keeps the two constructions
//! co-located and offers a couple of common “do the right thing” conveniences.

use earley_parsing_core::TokenKind;
use earley_parsing_core::local_lexing::LexConfig;

use super::{LexConfigBuilder, SourceRole, TableTerminalLex, TableTerminalLexBuilder};

/// A paired text-mode lexer + config.
#[derive(Debug, Clone)]
pub struct TextLexerKit<K>
where
    K: TokenKind,
{
    /// Table-driven lexer for text-mode local lexing.
    lexer: TableTerminalLex<K>,
    /// Configuration for cohorts, priorities, and trivia.
    lex: LexConfig<K>,
    source_roles: Vec<(K, SourceRole)>,
}

impl<K> TextLexerKit<K>
where
    K: TokenKind,
{
    /// Consume the kit and return `(lexer, lex_config)`.
    #[must_use]
    pub fn into_parts(self) -> (TableTerminalLex<K>, LexConfig<K>) {
        (self.lexer, self.lex)
    }

    /// Roles registered with this lexer for source-preserving tools.
    #[must_use]
    pub fn source_roles(&self) -> &[(K, SourceRole)] {
        &self.source_roles
    }
}

/// Builder for [`TextLexerKit`].
#[derive(Debug, Clone)]
pub struct TextLexerKitBuilder<K>
where
    K: TokenKind,
{
    lexer: TableTerminalLexBuilder<K>,
    config: LexConfigBuilder<K>,
    source_roles: Vec<(K, SourceRole)>,
}

impl<K> Default for TextLexerKitBuilder<K>
where
    K: TokenKind,
{
    fn default() -> Self {
        Self {
            lexer: TableTerminalLexBuilder::new(),
            config: LexConfigBuilder::new(),
            source_roles: Vec::new(),
        }
    }
}

impl<K> TextLexerKitBuilder<K>
where
    K: TokenKind,
{
    /// Start building a new kit.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure the underlying [`TableTerminalLexBuilder`].
    #[must_use]
    pub fn lexer(
        mut self,
        f: impl FnOnce(TableTerminalLexBuilder<K>) -> TableTerminalLexBuilder<K>,
    ) -> Self {
        let prior = self.lexer.clone();
        self.lexer = f(self.lexer);
        if self.lexer.same_lineage(&prior)
            && let Some(changed) = self
                .lexer
                .registrations()
                .strip_prefix(prior.registrations())
        {
            for kind in changed {
                self.source_roles
                    .retain(|(registered, _)| registered != kind);
            }
        } else {
            // The closure discarded the supplied builder. None of its old
            // scanner/role pairings is still justified.
            self.source_roles.clear();
        }
        self
    }

    /// Configure the underlying [`LexConfigBuilder`].
    #[must_use]
    pub fn lex_config(
        mut self,
        f: impl FnOnce(LexConfigBuilder<K>) -> LexConfigBuilder<K>,
    ) -> Self {
        self.config = f(self.config);
        self
    }

    /// Register a scanner and its editor role in one operation.
    ///
    /// Re-registering the same kind replaces both scanner and role. Whether
    /// parsing skips this kind is still controlled by `LexConfig::trivia`.
    #[must_use]
    pub fn scanner_bytes_option_with_source_role(
        mut self,
        kind: K,
        scanner: fn(&[u8], usize) -> Option<usize>,
        role: SourceRole,
    ) -> Self {
        self.lexer = self.lexer.scanner_bytes_option(kind, scanner);
        self.set_source_role(kind, role);
        self
    }

    fn set_source_role(&mut self, kind: K, role: SourceRole) {
        if let Some((_, existing)) = self
            .source_roles
            .iter_mut()
            .find(|(entry, _)| *entry == kind)
        {
            *existing = role;
        } else {
            self.source_roles.push((kind, role));
        }
    }

    /// Configure `kind` as an ASCII-whitespace token and treat it as trivia.
    ///
    /// This is a small convenience for the common “whitespace trivia” case:
    /// - the lexer recognizes ` \t\r\n` runs,
    /// - the config enables trivia canonicalization and adds the token kind.
    #[must_use]
    pub fn whitespace_trivia(mut self, kind: K) -> Self {
        self.lexer = self.lexer.whitespace(kind);
        self.config = self.config.add_trivia_terminals([kind]);
        self.set_source_role(kind, SourceRole::Whitespace);
        self
    }

    /// Finish building.
    #[must_use]
    pub fn build(self) -> TextLexerKit<K> {
        TextLexerKit {
            lexer: self.lexer.build(),
            lex: self.config.build(),
            source_roles: self.source_roles,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::TextLexerKitBuilder;
    use earley_parsing_core::grammar::Symbol;
    use earley_parsing_core::local_lexing::LongestThenPriority;
    use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        Ws,
        Ident,
        IfKw,
        Eq,
        EqEq,
    }

    impl fmt::Display for Tok {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{self:?}")
        }
    }

    fn scan_ident_ascii(input: &str, start: usize) -> Option<usize> {
        let bytes = input.as_bytes();
        let mut end = start;
        if end >= bytes.len() || !bytes[end].is_ascii_lowercase() {
            return None;
        }
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_lowercase() {
            end += 1;
        }
        Some(end)
    }

    #[test]
    fn kit_can_enforce_reserved_keyword_semantics() {
        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        builder.rule(s).rhs([Symbol::T(Tok::Ident)]);
        let unreachable = builder.nt("Unreachable").unwrap();
        builder.rule(unreachable).rhs([Symbol::T(Tok::IfKw)]);
        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);

        let options = TextParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();

        // IfKw and Ident both match "if", but cohort+priority makes IfKw win,
        // causing `S -> Ident` to reject the input.
        let kit = TextLexerKitBuilder::new()
            .whitespace_trivia(Tok::Ws)
            .lexer(|b| {
                b.scanner_str_option(Tok::Ident, scan_ident_ascii)
                    .byte_literal(Tok::IfKw, b"if")
            })
            .lex_config(|b| {
                b.add_keyword_ident_cohort(Tok::Ident, [Tok::IfKw])
                    .add_priority(Tok::IfKw, 10)
            })
            .build();

        let (mut lexer, lex) = kit.into_parts();
        let mut selector = LongestThenPriority;

        let result = parser
            .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(!result.accepted);
    }

    #[test]
    fn kit_operator_cohort_prevents_family_splitting_under_maximal_munch() {
        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        builder
            .rule(s)
            .rhs([Symbol::T(Tok::Eq), Symbol::T(Tok::Eq)]);
        let unreachable = builder.nt("Unreachable").unwrap();
        builder.rule(unreachable).rhs([Symbol::T(Tok::EqEq)]);
        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);

        let options = TextParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();

        // Under maximal munch, "==" should be tokenized as EqEq, not Eq Eq.
        let kit = TextLexerKitBuilder::new()
            .whitespace_trivia(Tok::Ws)
            .lexer(|b| b.byte_literal(Tok::EqEq, b"==").single_byte(Tok::Eq, b'='))
            .lex_config(|b| b.add_operator_cohort([Tok::Eq, Tok::EqEq]))
            .build();

        let (mut lexer, lex) = kit.into_parts();
        let mut selector = LongestThenPriority;

        let result = parser
            .parse_text_unbounded("==", &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(!result.accepted);
    }
}

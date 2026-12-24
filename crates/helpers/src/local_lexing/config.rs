// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Ergonomic helpers for constructing text-mode local-lexing configurations.
//!
//! The core engine’s configuration type is
//! [`earley_parsing_core::local_lexing::LexConfig`]. Constructing it directly is
//! explicit but can be verbose; these helpers provide a small amount of
//! convenience without introducing a second DSL.

use super::cohorts::{keyword_ident_cohort, operator_family_cohort};
use earley_parsing_core::TokenKind;
use earley_parsing_core::local_lexing::{LexConfig, TriviaConfig, TriviaMode};

/// Construct a [`TriviaConfig`] that enables deterministic trivia skipping via
/// canonicalization.
#[must_use]
pub fn canonicalize_trivia_config<K>(terminals: impl IntoIterator<Item = K>) -> TriviaConfig<K>
where
    K: TokenKind,
{
    TriviaConfig {
        mode: TriviaMode::Canonicalize,
        terminals: terminals.into_iter().collect(),
    }
}

/// A small builder for [`LexConfig`] that helps keep construction readable.
///
/// This builder does not attempt to replicate validation performed by
/// `earley-parsing-core` (duplicate terminals in cohorts, terminals present in
/// multiple cohorts, etc.). Those errors are reported when parsing via
/// `Parser::parse_text_unbounded(...)` compiles the legacy callback configuration.
#[derive(Debug, Clone)]
pub struct LexConfigBuilder<K>
where
    K: TokenKind,
{
    config: LexConfig<K>,
}

impl<K> Default for LexConfigBuilder<K>
where
    K: TokenKind,
{
    fn default() -> Self {
        Self {
            config: LexConfig::default(),
        }
    }
}

impl<K> LexConfigBuilder<K>
where
    K: TokenKind,
{
    /// Start building a new [`LexConfig`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Add terminals that should always be considered at every position.
    #[must_use]
    pub fn add_global(mut self, kinds: impl IntoIterator<Item = K>) -> Self {
        self.config.global.extend(kinds);
        self
    }

    /// Add a cohort (mutually competing terminal family).
    #[must_use]
    pub fn add_cohort(mut self, cohort: impl IntoIterator<Item = K>) -> Self {
        self.config.cohorts.push(cohort.into_iter().collect());
        self
    }

    /// Add a cohort suitable for classic `keyword vs ident` handling.
    ///
    /// This ensures that when either `ident` or one of `keywords` is demanded,
    /// the whole family is considered together.
    #[must_use]
    pub fn add_keyword_ident_cohort(
        mut self,
        ident: K,
        keywords: impl IntoIterator<Item = K>,
    ) -> Self {
        self.config
            .cohorts
            .push(keyword_ident_cohort(ident, keywords));
        self
    }

    /// Add an operator cohort (a competing family like `=`, `==`, `===`).
    #[must_use]
    pub fn add_operator_cohort(mut self, operators: impl IntoIterator<Item = K>) -> Self {
        self.config.cohorts.push(operator_family_cohort(operators));
        self
    }

    /// Add a priority entry for a terminal kind (larger wins).
    #[must_use]
    pub fn add_priority(mut self, kind: K, priority: u32) -> Self {
        self.config.priorities.push((kind, priority));
        self
    }

    /// Add many priority entries.
    #[must_use]
    pub fn add_priorities(mut self, entries: impl IntoIterator<Item = (K, u32)>) -> Self {
        self.config.priorities.extend(entries);
        self
    }

    /// Enable trivia canonicalization and set the trivia terminal set.
    #[must_use]
    pub fn canonicalize_trivia(mut self, terminals: impl IntoIterator<Item = K>) -> Self {
        self.config.trivia = canonicalize_trivia_config(terminals);
        self
    }

    /// Add trivia terminals and enable trivia canonicalization.
    ///
    /// This is an additive convenience over [`Self::canonicalize_trivia`]. It
    /// de-duplicates terminals while preserving first-seen order.
    #[must_use]
    pub fn add_trivia_terminals(mut self, terminals: impl IntoIterator<Item = K>) -> Self {
        self.config.trivia.mode = TriviaMode::Canonicalize;
        for kind in terminals {
            if !self.config.trivia.terminals.contains(&kind) {
                self.config.trivia.terminals.push(kind);
            }
        }
        self
    }

    /// Set the recovery-only (error tier) terminals.
    #[must_use]
    pub fn add_error_terminals(mut self, terminals: impl IntoIterator<Item = K>) -> Self {
        self.config.error_terminals.extend(terminals);
        self
    }

    /// Finish building and return the [`LexConfig`].
    #[must_use]
    pub fn build(self) -> LexConfig<K> {
        self.config
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::LexConfigBuilder;
    use earley_parsing_core::grammar::Symbol;
    use earley_parsing_core::local_lexing::{LexConfig, Lexed, LongestThenPriority, TerminalLex};
    use earley_parsing_core::{GrammarBuilder, Parser, TextParseOptions};
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        Ident,
        IfKw,
        Ws,
    }

    impl fmt::Display for Tok {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{self:?}")
        }
    }

    #[derive(Debug, Default)]
    struct TestLexer;

    impl TerminalLex<Tok> for TestLexer {
        fn lex_at(&mut self, kind: &Tok, input: &str, start: usize, out: &mut Vec<Lexed<Tok>>) {
            if start > input.len() || !input.is_char_boundary(start) {
                return;
            }

            match kind {
                Tok::Ws => {
                    let mut end = start;
                    for ch in input[start..].chars() {
                        if ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r' {
                            end += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    if end > start {
                        out.push(Lexed { kind: Tok::Ws, end });
                    }
                }
                Tok::IfKw => {
                    if input[start..].starts_with("if") {
                        out.push(Lexed {
                            kind: Tok::IfKw,
                            end: start + 2,
                        });
                    }
                }
                Tok::Ident => {
                    let mut end = start;
                    for ch in input[start..].chars() {
                        if ch.is_ascii_lowercase() {
                            end += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    if end > start {
                        out.push(Lexed {
                            kind: Tok::Ident,
                            end,
                        });
                    }
                }
            }
        }
    }

    #[test]
    fn keyword_ident_cohort_plus_priority_can_enforce_reserved_keywords() {
        // Grammar accepts identifiers only, but includes IfKw as an unreachable
        // terminal so it can participate in cohorts/priorities.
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

        let mut lexer = TestLexer;
        let mut selector = LongestThenPriority;

        // IfKw beats Ident on equal length; that causes parsing to reject `if`
        // as an identifier (reserved keyword semantics).
        let lex = LexConfigBuilder::new()
            .add_keyword_ident_cohort(Tok::Ident, [Tok::IfKw])
            .add_priority(Tok::IfKw, 10)
            .build();

        let result = parser
            .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(!result.accepted);

        // Flipping priority makes `if` parse as Ident.
        let mut lexer = TestLexer;
        let mut selector = LongestThenPriority;
        let lex = LexConfigBuilder::new()
            .add_keyword_ident_cohort(Tok::Ident, [Tok::IfKw])
            .add_priority(Tok::Ident, 10)
            .build();

        let result = parser
            .parse_text_unbounded("if", &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(result.accepted);
    }

    #[test]
    fn add_trivia_terminals_is_additive_and_deduplicates() {
        let lex: LexConfig<Tok> = LexConfigBuilder::new()
            .add_trivia_terminals([Tok::Ws])
            .add_trivia_terminals([Tok::Ws])
            .build();
        assert_eq!(
            lex.trivia.mode,
            earley_parsing_core::local_lexing::TriviaMode::Canonicalize
        );
        assert_eq!(lex.trivia.terminals, vec![Tok::Ws]);
    }

    #[test]
    fn canonicalize_trivia_skips_simple_whitespace() {
        // Grammar: two identifiers back-to-back. The input contains whitespace,
        // so it only parses when whitespace is configured as trivia.
        let mut builder = GrammarBuilder::new("S").unwrap();
        let s = builder.start();
        builder
            .rule(s)
            .rhs([Symbol::T(Tok::Ident), Symbol::T(Tok::Ident)]);
        let grammar = builder.build().unwrap();
        let parser = Parser::new(grammar);

        let options = TextParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();

        let mut lexer = TestLexer;
        let mut selector = LongestThenPriority;

        // No trivia: should reject at the whitespace.
        let lex: LexConfig<Tok> = LexConfig::default();
        let result = parser
            .parse_text_unbounded("a b", &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(!result.accepted);

        // With canonicalization: should accept.
        let mut lexer = TestLexer;
        let mut selector = LongestThenPriority;
        let lex = LexConfigBuilder::new()
            .canonicalize_trivia([Tok::Ws])
            .build();
        let result = parser
            .parse_text_unbounded("a b", &mut lexer, &mut selector, &lex, options)
            .unwrap();
        assert!(result.accepted);
    }
}

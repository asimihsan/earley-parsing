// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! End-to-end helper for text-mode parsing.
//!
//! Text-mode parsing needs three pieces authored together:
//! - a grammar,
//! - a per-terminal lexer (`TerminalLex`), and
//! - a local-lexing configuration (`LexConfig`).
//!
//! [`TextLanguageKit`] bundles those pieces and provides a one-line parse entrypoint.

use crate::local_lexing::{SourceRole, TableTerminalLex, TextLexerKit};
use crate::source_edit::{LayoutError, SourceLayout};
use earley_parsing_core::TokenKind;
use earley_parsing_core::cst::CstNode;
use earley_parsing_core::grammar::Grammar;
use earley_parsing_core::local_lexing::{LexConfig, LongestThenPriority, Selector, TerminalLex};
use earley_parsing_core::{ParseResult, Parser, TextParseError, TextParseOptions};
use std::sync::Arc;

/// A bundled text-mode language frontend: grammar + lexer + lex config.
///
/// # Example
/// ```rust
/// use earley_parsing_core::grammar::Symbol;
/// use earley_parsing_core::{GrammarBuilder, TextParseOptions};
/// use earley_parsing_helpers::lex::ascii;
/// use earley_parsing_helpers::local_lexing::{TextLanguageKit, TextLexerKitBuilder};
/// use std::fmt;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok { Ws, Ident }
///
/// impl fmt::Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// // Grammar: S -> Ident
/// let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
/// let s = builder.start();
/// builder.rule(s).rhs([Symbol::T(Tok::Ident)]);
/// let grammar = builder.build().unwrap();
///
/// let kit = TextLexerKitBuilder::new()
///     .whitespace_trivia(Tok::Ws)
///     .lexer(|b| b.scanner_bytes_option(Tok::Ident, ascii::scan_ident_ascii))
///     .build();
///
/// let options = TextParseOptions::builder()
///     .return_forest(false)
///     .compute_parse_count(false)
///     .build();
///
/// let mut lang = TextLanguageKit::new(grammar, kit);
/// let result = lang.parse_text_unbounded("hello", options).unwrap();
/// assert!(result.accepted);
/// ```
#[derive(Debug, Clone)]
pub struct TextLanguageKit<K>
where
    K: TokenKind,
{
    parser: Parser<K>,
    /// Text-mode lexer implementation (table-driven by default).
    lexer: TableTerminalLex<K>,
    /// Local-lexing configuration (cohorts, priorities, trivia canonicalization).
    lex: LexConfig<K>,
    source_roles: Vec<(K, SourceRole)>,
}

impl<K> TextLanguageKit<K>
where
    K: TokenKind,
{
    /// Construct a language kit from a grammar and a [`TextLexerKit`].
    #[must_use]
    pub fn new(grammar: impl Into<Arc<Grammar<K>>>, kit: TextLexerKit<K>) -> Self {
        let parser = Parser::new(grammar);
        let source_roles = kit.source_roles().to_vec();
        let (lexer, lex) = kit.into_parts();
        Self {
            parser,
            lexer,
            lex,
            source_roles,
        }
    }

    /// Access the underlying grammar.
    #[must_use]
    pub fn grammar(&self) -> &Grammar<K> {
        self.parser.grammar()
    }

    /// Lexical roles supplied by the same registrations used for parsing.
    #[must_use]
    pub fn source_roles(&self) -> &[(K, SourceRole)] {
        &self.source_roles
    }

    /// Read the parser's lexer without allowing its scanner table to drift
    /// from the source roles retained by this kit.
    #[must_use]
    pub const fn lexer(&self) -> &TableTerminalLex<K> {
        &self.lexer
    }

    /// Read the parser's lexical configuration.
    #[must_use]
    pub const fn lex_config(&self) -> &LexConfig<K> {
        &self.lex
    }

    /// Bind the selected CST to this kit's own lexer and trivia roles.
    ///
    /// # Errors
    /// Refuses a CST that does not cover the supplied source through the
    /// registered grammar terminals and parser-skipped trivia.
    pub fn source_layout(
        &mut self,
        text: impl Into<String>,
        cst: &CstNode<K>,
    ) -> Result<SourceLayout<K>, LayoutError<K>> {
        SourceLayout::from_cst(
            text,
            cst,
            self.parser.grammar(),
            &mut self.lexer,
            &self.lex,
            &self.source_roles,
        )
    }

    /// Parse a UTF-8 string input using the default deterministic selector
    /// ([`LongestThenPriority`]).
    ///
    /// # Errors
    /// Returns [`TextParseError`] for invalid lex configuration or lexer contract
    /// violations.
    pub fn parse_text_unbounded(
        &mut self,
        input: &str,
        options: TextParseOptions,
    ) -> Result<ParseResult<K>, TextParseError<K>> {
        let mut selector = LongestThenPriority;
        self.parse_text_with_selector_unbounded(input, &mut selector, options)
    }

    /// Parse a UTF-8 string input using a caller-provided selector.
    ///
    /// This is the escape hatch for:
    /// - ambiguity-preserving selectors (`AllMaximalByLength`, `KeepAll`), or
    /// - recovery-oriented selectors (future work).
    ///
    /// # Errors
    /// Returns [`TextParseError`] for invalid lex configuration or lexer contract
    /// violations.
    pub fn parse_text_with_selector_unbounded(
        &mut self,
        input: &str,
        selector: &mut impl Selector<K>,
        options: TextParseOptions,
    ) -> Result<ParseResult<K>, TextParseError<K>> {
        self.parser
            .parse_text_unbounded(input, &mut self.lexer, selector, &self.lex, options)
    }

    /// Parse using a caller-provided lexer and selector, but this kit's grammar and
    /// lex config.
    ///
    /// This is useful for advanced cases where the lexer is stateful and cannot
    /// be stored as a simple table.
    ///
    /// # Errors
    /// Returns [`TextParseError`] for invalid lex configuration or lexer contract
    /// violations.
    pub fn parse_text_with_lexer_unbounded(
        &self,
        input: &str,
        lexer: &mut impl TerminalLex<K>,
        selector: &mut impl Selector<K>,
        options: TextParseOptions,
    ) -> Result<ParseResult<K>, TextParseError<K>> {
        self.parser
            .parse_text_unbounded(input, lexer, selector, &self.lex, options)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::TextLanguageKit;
    use crate::lex::ascii;
    use crate::local_lexing::TextLexerKitBuilder;
    use earley_parsing_core::grammar::Symbol;
    use earley_parsing_core::{GrammarBuilder, TextParseOptions};
    use std::fmt;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        Ws,
        Ident,
    }

    impl fmt::Display for Tok {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{self:?}")
        }
    }

    #[test]
    fn kit_parses_text_with_default_selector() {
        let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
        let s = builder.start();
        builder.rule(s).rhs([Symbol::T(Tok::Ident)]);
        let grammar = builder.build().unwrap();

        let kit = TextLexerKitBuilder::new()
            .whitespace_trivia(Tok::Ws)
            .lexer(|b| b.scanner_bytes_option(Tok::Ident, ascii::scan_ident_ascii))
            .build();

        let options = TextParseOptions::builder()
            .return_forest(false)
            .compute_parse_count(false)
            .build();

        let mut lang = TextLanguageKit::new(grammar, kit);
        let result = lang.parse_text_unbounded("hello \n", options).unwrap();
        assert!(result.accepted);
    }
}

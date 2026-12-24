// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Happy-path parser API built on the Earley driver.

mod expectation;
mod options;
pub mod resumable;
mod stats;

pub use expectation::ExpectedTerminal;
pub use options::{ParseOptions, TextParseLimits, TextParseMode, TextParseOptions};
pub use stats::{ParseStats, ParseStatsMode, TextParseStats};

use crate::Span;
use crate::earley::driver::{Earley, EarleyArtifacts};
use crate::earley::item::PrettyItem;
use crate::forest::{ParseCount, ParseForest};
use crate::grammar::Grammar;
use crate::local_lexing::{LexConfig, Selector, TerminalLex, TextParseError};
use crate::token::{TokenKind, TokenLike};
pub(crate) use expectation::RejectionInfo;
use std::fmt;
use std::sync::Arc;

#[cfg(feature = "events")]
use crate::event::Event;
#[cfg(feature = "events")]
use crate::trace::{Trace, TraceFormatter};

/// Structured parse error with optional location and expectation details.
///
/// # Example
/// ```rust
/// use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
/// use earley_parsing_core::grammar::Symbol;
/// use earley_parsing_core::test_util::Tok;
///
/// let mut builder = GrammarBuilder::new("S").unwrap();
/// let s = builder.start();
/// builder.rule(s).rhs([Symbol::T(Tok::A)]);
/// let grammar = builder.build().unwrap();
///
/// let parser = Parser::new(grammar);
/// let result = parser.parse(&[Tok::B], ParseOptions::default());
/// let error = result.error.expect("parse error");
/// assert_eq!(error.position, 0);
/// assert_eq!(error.unexpected, Some(Tok::B));
/// assert_eq!(error.expected(), &[Tok::A]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError<T: TokenKind> {
    /// Input position (token index) where parsing failed.
    pub position: usize,

    /// Optional span for the unexpected token.
    pub span: Option<Span>,

    /// Optional lexeme for the unexpected token.
    pub lexeme: Option<String>,

    /// Unexpected token kind, if available (None for EOF).
    pub unexpected: Option<T>,

    /// Set of expected terminal kinds at the failure position.
    expected: Vec<T>,
    expected_origins: Vec<ExpectedTerminal<T>>,
}

impl<T: TokenKind> ParseError<T> {
    /// The distinct expected terminal kinds, ordered by their display names.
    #[must_use]
    pub fn expected(&self) -> &[T] {
        &self.expected
    }

    /// Grammar slots with a terminal at the dot, ordered by production and slot.
    ///
    /// Several productions can expect the same terminal. Repeated activations
    /// of the same production slot appear once.
    #[must_use]
    pub fn expected_origins(&self) -> &[ExpectedTerminal<T>] {
        &self.expected_origins
    }

    pub(crate) fn from_text_rejection(info: RejectionInfo<T>) -> Self {
        Self {
            position: info.position,
            span: None,
            lexeme: None,
            unexpected: None,
            expected: info.kinds,
            expected_origins: info.origins,
        }
    }

    pub(crate) fn from_rejection<InputTok>(info: RejectionInfo<T>, tokens: &[InputTok]) -> Self
    where
        InputTok: TokenLike<Kind = T>,
    {
        let (span, lexeme, unexpected) = tokens.get(info.position).map_or_else(
            || (None, None, None),
            |tok| {
                (
                    tok.span(),
                    tok.lexeme().map(str::to_string),
                    Some(*tok.kind()),
                )
            },
        );

        Self {
            span,
            lexeme,
            unexpected,
            ..Self::from_text_rejection(info)
        }
    }
}

impl<T: TokenKind> fmt::Display for ParseError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unexpected = self.lexeme.as_ref().map_or_else(
            || {
                self.unexpected.as_ref().map_or_else(
                    || "end of input".to_string(),
                    |kind| format!("token `{kind}`"),
                )
            },
            |lexeme| format!("token `{lexeme}`"),
        );

        let location = self.span.map_or_else(
            || format!("position {}", self.position),
            |span| format!("{}..{}", span.start(), span.end()),
        );

        write!(f, "unexpected {unexpected} at {location}")?;

        if !self.expected.is_empty() {
            let expected = self
                .expected
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            write!(f, ", expected one of: {expected}")?;
        }

        Ok(())
    }
}

impl<T: TokenKind> std::error::Error for ParseError<T> {}

/// Result of a parse invocation.
#[derive(Debug, Clone)]
pub struct ParseResult<T: TokenKind> {
    /// Whether the input was accepted by the grammar.
    pub accepted: bool,

    /// Span of the parsed input in the parser's coordinate system.
    ///
    /// - Token-stream parsing: token indices `[0, tokens.len())`.
    /// - Text/local-lexing parsing: byte offsets `[start_pos, input.len())` (start may be non-zero
    ///   due to trivia canonicalization).
    pub parsed_span: Span,

    /// Farthest accepting byte column observed in an opt-in text parse.
    /// The input need not end there. Lexical decisions are those of the full
    /// input, so parsing a separately truncated string may select other tokens.
    pub accepted_prefix_end: Option<usize>,

    /// Number of parses represented by the forest (if computed).
    pub parse_count: Option<ParseCount>,

    /// Optional parse forest (SPPF).
    pub forest: Option<ParseForest<T>>,

    /// Optional parse error.
    pub error: Option<ParseError<T>>,

    /// Optional chart snapshot (pretty items).
    pub chart: Option<Vec<Vec<PrettyItem>>>,

    /// Optional raw event stream (feature-gated).
    #[cfg(feature = "events")]
    pub events: Option<Vec<Event<T>>>,

    /// Optional reconstructed trace (feature-gated).
    #[cfg(feature = "events")]
    pub trace: Option<Trace>,

    /// Optional deterministic parse statistics.
    pub stats: Option<ParseStats>,
}

/// Ergonomic parser wrapper around the Earley driver.
///
/// # Examples
/// ## Enum-based terminals
/// ```rust
/// use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
/// use earley_parsing_core::grammar::Symbol;
/// use std::fmt::{self, Display};
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok { Id, Plus }
///
/// impl Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// let mut builder = GrammarBuilder::new("Expr").unwrap();
/// let expr = builder.start();
/// builder.rule(expr).rhs([Symbol::T(Tok::Id)]);
/// let grammar = builder.build().unwrap();
///
/// let parser = Parser::new(grammar);
/// let tokens = [Tok::Id];
/// let result = parser.parse(&tokens, ParseOptions::default());
/// assert!(result.accepted);
/// ```
///
/// ## String terminals
/// ```rust
/// use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
/// use earley_parsing_core::grammar::Symbol;
///
/// let mut builder = GrammarBuilder::new("S").unwrap();
/// let s = builder.start();
/// builder.rule(s).rhs([Symbol::T("a")]);
/// let grammar = builder.build().unwrap();
///
/// let parser = Parser::new(grammar);
/// let tokens = ["a"];
/// let result = parser.parse(&tokens, ParseOptions::default());
/// assert!(result.accepted);
/// ```
///
/// ## Events (feature-gated)
/// ```rust
/// # #[cfg(feature = "events")] {
/// use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
/// use earley_parsing_core::grammar::Symbol;
/// use earley_parsing_core::test_util::Tok;
///
/// let mut builder = GrammarBuilder::new("S").unwrap();
/// let s = builder.start();
/// builder.rule(s).rhs([Symbol::T(Tok::A)]);
/// let grammar = builder.build().unwrap();
///
/// let parser = Parser::new(grammar);
/// let result = parser.parse(&[Tok::A], ParseOptions::builder().capture_events(true).build());
/// assert!(result.events.is_some());
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Parser<T: TokenKind> {
    grammar: Arc<Grammar<T>>,
}

impl<T: TokenKind> Parser<T> {
    /// Create a new parser from a grammar.
    #[must_use]
    pub fn new(grammar: impl Into<Arc<Grammar<T>>>) -> Self {
        Self {
            grammar: grammar.into(),
        }
    }

    /// Access the underlying grammar.
    #[must_use]
    pub fn grammar(&self) -> &Grammar<T> {
        &self.grammar
    }

    /// Parse an input token sequence with the given options.
    ///
    /// Pass [`ParseOptions`] for token input. [`TextParseOptions`] belongs to
    /// [`Self::parse_text_unbounded`].
    ///
    /// ```compile_fail,E0308
    /// use earley_parsing_core::test_util::Tok;
    /// use earley_parsing_core::{Parser, TextParseOptions};
    ///
    /// # fn parse_tokens(parser: &Parser<Tok>) {
    /// parser.parse(&[Tok::A], TextParseOptions::default());
    /// # }
    /// ```
    pub fn parse<InputTok>(&self, tokens: &[InputTok], options: ParseOptions) -> ParseResult<T>
    where
        InputTok: TokenLike<Kind = T>,
    {
        let token_kinds: Vec<T> = tokens.iter().map(|tok| *tok.kind()).collect();

        let use_sppf = options.return_forest || options.compute_parse_count;

        let builder = Earley::builder()
            .grammar(self.grammar.clone())
            .tokens(&token_kinds)
            .use_sppf(use_sppf)
            .collect_stats(options.collect_stats);

        #[cfg(feature = "events")]
        let builder = {
            let capture_events = options.capture_events || options.return_trace;
            builder.capture_events(capture_events)
        };

        let mut earley = builder.build();
        let accepted = earley.recognize();
        let rejection = if accepted {
            None
        } else {
            Some(earley.rejection_info())
        };

        let chart = if options.return_chart {
            Some(earley.pretty_chart())
        } else {
            None
        };

        let parse_count = if options.compute_parse_count {
            Some(earley.parse_count())
        } else {
            None
        };

        let stats = if options.collect_stats {
            Some(earley.stats())
        } else {
            None
        };

        let EarleyArtifacts {
            sppf,
            #[cfg(feature = "events")]
            events,
        } = earley.into_artifacts();

        let forest = if options.return_forest {
            Some(sppf)
        } else {
            debug_assert!(
                use_sppf || sppf.is_empty(),
                "SPPF should be empty when disabled"
            );
            None
        };

        let error = rejection.map(|info| ParseError::from_rejection(info, tokens));

        #[cfg(feature = "events")]
        let (events_opt, trace_opt) = {
            if options.capture_events || options.return_trace {
                let trace = if options.return_trace {
                    Some(TraceFormatter::from_events(&events, &self.grammar))
                } else {
                    None
                };
                (Some(events), trace)
            } else {
                (None, None)
            }
        };

        ParseResult {
            accepted,
            parsed_span: Span::new(0, tokens.len()),
            accepted_prefix_end: None,
            parse_count,
            forest,
            error,
            chart,
            #[cfg(feature = "events")]
            events: events_opt,
            #[cfg(feature = "events")]
            trace: trace_opt,
            stats,
        }
    }

    /// Parse through the legacy, synchronous callback path without a work bound.
    ///
    /// This path may execute arbitrary lexer and selector work. New interactive
    /// consumers must use [`resumable`](self::resumable) instead.
    ///
    /// This is the legacy "Mode B" API described in the local-lexing plan:
    /// - positions are **byte offsets** into `input`,
    /// - lexing is demand-driven (plus global/cohort expansion),
    /// - selection is explicit and deterministic (Phase 1 admits at most one token per position).
    ///
    /// # Errors
    /// Returns [`TextParseError`] for invalid lex configuration or for Phase 1
    /// contract violations by the lexer (ε tokens, multiple candidates, invalid spans).
    pub fn parse_text_unbounded(
        &self,
        input: &str,
        lexer: &mut impl TerminalLex<T>,
        selector: &mut impl Selector<T>,
        lex: &LexConfig<T>,
        options: TextParseOptions,
    ) -> Result<ParseResult<T>, TextParseError<T>> {
        crate::local_lexing::parse_text_unbounded(
            &self.grammar,
            input,
            lexer,
            selector,
            lex,
            options,
        )
    }
}

pub use crate::earley::item::{Phase as ChartPhase, PrettyItem as ChartItem};

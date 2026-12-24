// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Concrete Syntax Tree (CST) extraction from the SPPF.
//!
//! The core Earley driver can build a Shared Packed Parse Forest (SPPF) that
//! compactly represents **all** parses. This module provides a stable way to
//! extract a **single** Concrete Syntax Tree:
//!
//! - Intermediate/binarization nodes are removed.
//! - Ambiguity is resolved by using a chosen [`forest::ParseTree`] (or alt 0 by
//!   default via [`parser::ParseResult::cst`]).
//! - Optional epsilon nodes can be included for empty productions.
//!
//! # Example
//! ```rust
//! use earley_parsing_core::cst::{CstNode, CstOptions};
//! use earley_parsing_core::grammar::Symbol;
//! use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
//! use earley_parsing_core::test_util::Tok;
//! use std::sync::Arc;
//!
//! let mut builder = GrammarBuilder::new("S").unwrap();
//! let s = builder.start();
//! builder.rule(s).rhs([Symbol::T(Tok::A), Symbol::T(Tok::B)]);
//! let grammar = Arc::new(builder.build().unwrap());
//! let parser = Parser::new(grammar.clone());
//!
//! let tokens = [Tok::A, Tok::B];
//! let result = parser.parse(&tokens, ParseOptions::default());
//! let cst = result
//!     .cst(parser.grammar(), &tokens, CstOptions::default())
//!     .expect("cst extraction");
//!
//! match cst {
//!     CstNode::NonTerminal { children, .. } => assert_eq!(children.len(), 2),
//!     other => panic!("expected non-terminal root, got {other:?}"),
//! }
//! ```

mod extract;
mod source;
mod visualization;

use crate::Span;
use crate::TokenKind;
use crate::forest::Traversal;
use crate::grammar::{Grammar, NonTerm, Symbol};
use crate::parser::ParseResult;
use thiserror::Error;

pub use source::TerminalSource;
pub use source::TokenSpanSource;
pub use visualization::CstVizOpts;

/// Options for CST extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CstOptions {
    /// When `true`, include explicit [`CstNode::Epsilon`] children for empty
    /// productions.
    pub include_epsilons: bool,

    /// When `true`, include internal helper non-terminals in the CST.
    ///
    /// When `false` (default), helper-generated non-terminals are replaced by
    /// [`CstNode::Hidden`].
    pub include_internal: bool,
}

impl Default for CstOptions {
    fn default() -> Self {
        Self {
            include_epsilons: true,
            include_internal: false,
        }
    }
}

/// Errors that can occur while extracting a CST.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CstError {
    /// The parse result did not include a forest.
    #[error("parse forest unavailable; enable ParseOptions::return_forest")]
    ForestUnavailable,

    /// The forest did not contain a root for the requested start symbol / input length.
    #[error("parse forest has no root (input rejected or forest incomplete)")]
    NoRoot,

    /// A root existed, but no concrete parse tree could be enumerated.
    #[error("parse forest root exists, but no parse tree could be enumerated")]
    NoParseTree,

    /// The parse tree traversal encountered a cycle.
    #[error("cycle detected in SPPF at node {id:?}")]
    CycleDetected {
        /// The SPPF node where a cycle was detected.
        id: crate::earley::sppf::SppfId,
    },

    /// A non-terminal node with an empty family was found, but the grammar
    /// has no empty production for that non-terminal.
    #[error("non-terminal {symbol} has no empty production, but SPPF contains an epsilon node")]
    MissingEpsilonProduction {
        /// The non-terminal symbol.
        symbol: NonTerm,
    },

    /// A terminal node covered an unexpected token span.
    #[error("terminal node has invalid input span {input_span} (expected length 1 token)")]
    InvalidTerminalSpan {
        /// Input span from the SPPF.
        input_span: Span,
    },

    /// An input span from the SPPF was not a valid slice/range for the provided source.
    #[error("input span {input_span} is not valid for the provided terminal source")]
    InvalidInputSpan {
        /// Input span from the SPPF.
        input_span: Span,
    },

    /// An SPPF node had no packed alternatives, where at least one was expected.
    #[error("SPPF node {id:?} has no packed alternatives")]
    MissingPackedFamily {
        /// The SPPF node id.
        id: crate::earley::sppf::SppfId,
    },

    /// An unexpected packed-production marker appeared where a grammar production was expected.
    #[error("unexpected terminal-leaf packed edge under non-terminal node {id:?}")]
    UnexpectedTerminalLeaf {
        /// The SPPF node id.
        id: crate::earley::sppf::SppfId,
    },
}

/// A stable Concrete Syntax Tree node.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CstNode<T: TokenKind> {
    /// Terminal leaf corresponding to a terminal symbol in the input.
    Terminal {
        /// Terminal kind from the grammar.
        kind: T,
        /// Input span of the terminal in the parser's coordinate system.
        ///
        /// - Token-stream parsing: token indices.
        /// - Text/local-lexing parsing: byte offsets.
        input_span: Span,
        /// Optional source span (typically a byte span) if available.
        source_span: Option<Span>,
        /// Optional lexeme text for this terminal.
        lexeme: Option<String>,
    },

    /// Epsilon marker (empty string). Only emitted when
    /// [`CstOptions::include_epsilons`] is `true`.
    Epsilon {
        /// Input span (always empty).
        input_span: Span,
        /// Optional source span.
        source_span: Option<Span>,
    },

    /// Non-terminal node labelled by a grammar production.
    NonTerminal {
        /// Non-terminal symbol.
        symbol: NonTerm,
        /// Production index in [`Grammar::productions`].
        production: usize,
        /// Input span of this node in the parser's coordinate system.
        input_span: Span,
        /// Optional source span (typically a byte span) if available.
        source_span: Option<Span>,
        /// Child nodes in left-to-right order.
        children: Vec<Self>,
    },

    /// Marker node used when internal helper non-terminals are hidden.
    ///
    /// This preserves an explicit grouping boundary in the CST without exposing
    /// helper-generated non-terminal names.
    Hidden {
        /// Input span of this node in the parser's coordinate system.
        input_span: Span,
        /// Optional source span (typically a byte span) if available.
        source_span: Option<Span>,
        /// Child nodes in left-to-right order.
        children: Vec<Self>,
    },
}

impl<T: TokenKind> CstNode<T> {
    /// Input span of this node.
    #[must_use]
    pub const fn input_span(&self) -> Span {
        match self {
            Self::Terminal { input_span, .. }
            | Self::Epsilon { input_span, .. }
            | Self::NonTerminal { input_span, .. }
            | Self::Hidden { input_span, .. } => *input_span,
        }
    }
}

/// Iterator adaptor that yields CSTs for every parse tree in an SPPF traversal.
#[derive(Debug, Clone)]
pub struct CstTraversal<'a, 'b, T: TokenKind, InputTok>
where
    InputTok: TerminalSource<T> + ?Sized,
{
    traversal: Traversal<'a, T>,
    grammar: &'b Grammar<T>,
    source: &'b InputTok,
    options: CstOptions,
}

impl<T, InputTok> Iterator for CstTraversal<'_, '_, T, InputTok>
where
    T: TokenKind,
    InputTok: TerminalSource<T> + ?Sized,
{
    type Item = Result<CstNode<T>, CstError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.traversal
            .next()
            .map(|tree| tree.to_cst(self.grammar, self.source, self.options))
    }
}

impl<'a, T: TokenKind> Traversal<'a, T> {
    /// Convert a parse-tree traversal into a CST traversal.
    ///
    /// This is the ergonomic way to iterate over **all** possible CSTs for an
    /// ambiguous forest:
    ///
    /// ```rust
    /// # use earley_parsing_core::cst::CstOptions;
    /// # use earley_parsing_core::forest::Traversal;
    /// # use earley_parsing_core::grammar::Symbol;
    /// # use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser};
    /// # use earley_parsing_core::test_util::Tok;
    /// # use std::sync::Arc;
    /// let mut builder = GrammarBuilder::new("S").unwrap();
    /// let s = builder.start();
    /// builder.rule(s).rhs([Symbol::N(s), Symbol::T(Tok::Plus), Symbol::N(s)]).alt([Symbol::T(Tok::Id)]);
    /// let grammar = Arc::new(builder.build().unwrap());
    ///
    /// let parser = Parser::new(grammar.clone());
    /// let tokens = [Tok::Id, Tok::Plus, Tok::Id];
    /// let result = parser.parse(&tokens, ParseOptions::default());
    /// let forest = result.forest.as_ref().expect("forest");
    /// let root = forest.root(Symbol::N(grammar.start), tokens.len()).expect("root");
    ///
    /// let csts: Vec<_> = Traversal::new(forest, root)
    ///     .csts(&grammar, &tokens, CstOptions::default())
    ///     .collect();
    /// assert_eq!(csts.len(), 1);
    /// ```
    pub const fn csts<'b, InputTok>(
        self,
        grammar: &'b Grammar<T>,
        source: &'b InputTok,
        options: CstOptions,
    ) -> CstTraversal<'a, 'b, T, InputTok>
    where
        InputTok: TerminalSource<T> + ?Sized,
    {
        CstTraversal {
            traversal: self,
            grammar,
            source,
            options,
        }
    }
}

impl<T: TokenKind> ParseResult<T> {
    /// Extract a deterministic CST from this parse result.
    ///
    /// When the forest is ambiguous, this selects **alternative 0** at every
    /// ambiguous SPPF node (the same choices as [`Traversal::new`]'s first tree).
    ///
    /// # Errors
    /// - [`CstError::ForestUnavailable`] if the parse result did not include a forest
    ///   (enable [`crate::ParseOptions::return_forest`]).
    /// - [`CstError::NoRoot`] if the forest has no root for `grammar.start` and the
    ///   given token length (typically because the input was rejected).
    /// - [`CstError::NoParseTree`] if the forest root exists but cannot be enumerated.
    /// - Any CST-construction error, such as cycle detection or invalid terminal spans.
    pub fn cst<InputTok>(
        &self,
        grammar: &Grammar<T>,
        source: &InputTok,
        options: CstOptions,
    ) -> Result<CstNode<T>, CstError>
    where
        InputTok: TerminalSource<T> + ?Sized,
    {
        let forest = self.forest.as_ref().ok_or(CstError::ForestUnavailable)?;

        let root = forest
            .root_span(Symbol::N(grammar.start), self.parsed_span)
            .ok_or(CstError::NoRoot)?;

        let tree = Traversal::new(forest, root)
            .next()
            .ok_or(CstError::NoParseTree)?;
        tree.to_cst(grammar, source, options)
    }

    /// Iterate over **all** possible CSTs represented by this parse result.
    ///
    /// This is useful for ambiguous grammars where you want to enumerate every
    /// derivation as a CST.
    ///
    /// # Errors
    /// - [`CstError::ForestUnavailable`] if the parse result did not include a forest
    ///   (enable [`crate::ParseOptions::return_forest`]).
    /// - [`CstError::NoRoot`] if the forest has no root for `grammar.start` and the
    ///   given token length (typically because the input was rejected).
    pub fn csts<'a, 'b, InputTok>(
        &'a self,
        grammar: &'b Grammar<T>,
        source: &'b InputTok,
        options: CstOptions,
    ) -> Result<CstTraversal<'a, 'b, T, InputTok>, CstError>
    where
        InputTok: TerminalSource<T> + ?Sized,
    {
        let forest = self.forest.as_ref().ok_or(CstError::ForestUnavailable)?;

        let root = forest
            .root_span(Symbol::N(grammar.start), self.parsed_span)
            .ok_or(CstError::NoRoot)?;

        Ok(Traversal::new(forest, root).csts(grammar, source, options))
    }
}

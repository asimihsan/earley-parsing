// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::CstError;
use crate::Span;
use crate::TokenKind;
use crate::token::TokenLike;

/// Abstraction over things that can provide lexeme/span metadata for CST extraction.
///
/// CST extraction is driven by SPPF node spans. In token-stream parsing those spans are token
/// indices, while in text/local-lexing parsing those spans are byte offsets into the original
/// `&str` input.
pub trait TerminalSource<T: TokenKind> {
    /// Return the lexeme text for a terminal node covering `input_span`.
    ///
    /// # Errors
    /// Returns [`CstError::InvalidInputSpan`] if `input_span` is not valid for this source.
    fn terminal_lexeme(&self, kind: &T, input_span: Span) -> Result<Option<String>, CstError>;

    /// Return an optional "source span" for a node covering `input_span`.
    ///
    /// This is typically a byte span that can be used for diagnostics. For text mode it is the
    /// same as `input_span`. For token-stream mode it is derived from `TokenLike::span()` and
    /// may be `None` when the input token type carries no source spans.
    ///
    /// # Errors
    /// Returns [`CstError::InvalidInputSpan`] if `input_span` is not valid for this source.
    fn span_source_span(&self, input_span: Span) -> Result<Option<Span>, CstError>;
}

/// Token-stream terminal source that recovers missing lexemes from the original input.
///
/// Use this when your input token type does **not** store lexeme strings (e.g.
/// span-only tokens), but you still want CST extraction to populate
/// `CstNode::Terminal.lexeme` when `CstVizOpts.show_lexemes` is enabled.
#[derive(Debug, Clone, Copy)]
pub struct TokenSpanSource<'a, InputTok> {
    tokens: &'a [InputTok],
    input: &'a str,
}

impl<'a, InputTok> TokenSpanSource<'a, InputTok> {
    /// Construct a new token-span-backed CST terminal source.
    #[must_use]
    pub const fn new(tokens: &'a [InputTok], input: &'a str) -> Self {
        Self { tokens, input }
    }
}

impl<T, InputTok> TerminalSource<T> for TokenSpanSource<'_, InputTok>
where
    T: TokenKind,
    InputTok: TokenLike<Kind = T>,
{
    fn terminal_lexeme(&self, _kind: &T, input_span: Span) -> Result<Option<String>, CstError> {
        if input_span.len() != 1 {
            return Err(CstError::InvalidTerminalSpan { input_span });
        }

        let tok_idx = input_span.start();
        let tok = self
            .tokens
            .get(tok_idx)
            .ok_or(CstError::InvalidInputSpan { input_span })?;

        if let Some(lexeme) = tok.lexeme() {
            return Ok(Some(lexeme.to_string()));
        }

        let Some(source_span) = tok.span() else {
            return Ok(None);
        };

        let slice = self
            .input
            .get(source_span.as_range())
            .ok_or(CstError::InvalidInputSpan {
                input_span: source_span,
            })?;
        Ok(Some(slice.to_string()))
    }

    fn span_source_span(&self, input_span: Span) -> Result<Option<Span>, CstError> {
        self.tokens.span_source_span(input_span)
    }
}

impl<T, InputTok> TerminalSource<T> for [InputTok]
where
    T: TokenKind,
    InputTok: TokenLike<Kind = T>,
{
    fn terminal_lexeme(&self, _kind: &T, input_span: Span) -> Result<Option<String>, CstError> {
        if input_span.len() != 1 {
            return Err(CstError::InvalidTerminalSpan { input_span });
        }

        let tok_idx = input_span.start();
        let tok = self
            .get(tok_idx)
            .ok_or(CstError::InvalidInputSpan { input_span })?;
        Ok(tok.lexeme().map(str::to_string))
    }

    fn span_source_span(&self, input_span: Span) -> Result<Option<Span>, CstError> {
        if input_span.is_empty() {
            return Ok(None);
        }

        if input_span.end() > self.len() {
            return Err(CstError::InvalidInputSpan { input_span });
        }

        let start_idx = input_span.start();
        let end_inclusive = input_span
            .end()
            .checked_sub(1)
            .ok_or(CstError::InvalidInputSpan { input_span })?;

        let Some(start) = self.get(start_idx).and_then(TokenLike::span) else {
            return Ok(None);
        };
        let Some(end) = self.get(end_inclusive).and_then(TokenLike::span) else {
            return Ok(None);
        };

        Ok(Some(Span::new(start.start(), end.end())))
    }
}

impl<T, InputTok, const N: usize> TerminalSource<T> for [InputTok; N]
where
    T: TokenKind,
    InputTok: TokenLike<Kind = T>,
{
    fn terminal_lexeme(&self, kind: &T, input_span: Span) -> Result<Option<String>, CstError> {
        self.as_slice().terminal_lexeme(kind, input_span)
    }

    fn span_source_span(&self, input_span: Span) -> Result<Option<Span>, CstError> {
        self.as_slice().span_source_span(input_span)
    }
}

impl<T, InputTok> TerminalSource<T> for Vec<InputTok>
where
    T: TokenKind,
    InputTok: TokenLike<Kind = T>,
{
    fn terminal_lexeme(&self, kind: &T, input_span: Span) -> Result<Option<String>, CstError> {
        self.as_slice().terminal_lexeme(kind, input_span)
    }

    fn span_source_span(&self, input_span: Span) -> Result<Option<Span>, CstError> {
        self.as_slice().span_source_span(input_span)
    }
}

impl<T> TerminalSource<T> for str
where
    T: TokenKind,
{
    fn terminal_lexeme(&self, _kind: &T, input_span: Span) -> Result<Option<String>, CstError> {
        let slice = self
            .get(input_span.as_range())
            .ok_or(CstError::InvalidInputSpan { input_span })?;
        Ok(Some(slice.to_string()))
    }

    fn span_source_span(&self, input_span: Span) -> Result<Option<Span>, CstError> {
        let _ = self
            .get(input_span.as_range())
            .ok_or(CstError::InvalidInputSpan { input_span })?;
        Ok(Some(input_span))
    }
}

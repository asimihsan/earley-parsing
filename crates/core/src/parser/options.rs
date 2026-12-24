// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use bon::bon;

/// Options for [`crate::parser::Parser::parse`].
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, bon::Builder)]
pub struct ParseOptions {
    /// Build and return the parse forest in [`crate::parser::ParseResult::forest`].
    #[builder(default = true)]
    pub return_forest: bool,

    /// Compute and return the parse count in [`crate::parser::ParseResult::parse_count`].
    #[builder(default = true)]
    pub compute_parse_count: bool,

    /// Return a pretty-printed chart snapshot in [`crate::parser::ParseResult::chart`].
    #[builder(default = false)]
    pub return_chart: bool,

    /// Collect deterministic parse statistics in [`crate::parser::ParseResult::stats`].
    #[builder(default = false)]
    pub collect_stats: bool,

    /// Capture and return the raw event stream.
    #[cfg(feature = "events")]
    #[builder(default = false)]
    pub capture_events: bool,

    /// Build and return a trace reconstructed from events.
    #[cfg(feature = "events")]
    #[builder(default = false)]
    pub return_trace: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self::builder().build()
    }
}

/// Text-mode-only local-lexing limits (caps) to guard against ambiguity blowups.
#[derive(Debug, Default, Clone, Copy, bon::Builder)]
pub struct TextParseLimits {
    /// Maximum number of tokens admitted at a single start position.
    ///
    /// This is a guardrail against lexical ambiguity blowups when using permissive
    /// lexers and/or selectors like `KeepAll`.
    pub max_tokens_per_position: Option<usize>,

    /// Maximum total number of admitted tokens across the whole parse.
    pub max_tokens_total: Option<usize>,

    /// Maximum number of active chart positions (sparse columns).
    ///
    /// Positions are byte offsets in the input; this cap prevents allocating an
    /// unbounded number of sparse columns on hostile inputs.
    pub max_active_positions: Option<usize>,
}

/// Parse modes for text-mode local-lexing parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextParseMode {
    /// Strict parsing (default): no ε tokens and no error-tier terminals.
    #[default]
    Strict,
    /// Enable tolerant parsing / recovery via a two-pass strategy:
    /// - Pass A: Strict
    /// - Pass B: enable ε tokens + error-tier terminals (only if Pass A rejects)
    RecoveryEnabled,
}

/// Options for [`crate::parser::Parser::parse_text_unbounded`].
///
/// This wraps the shared [`ParseOptions`] plus text-mode-only caps.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextParseOptions {
    /// Shared mode-agnostic parse options.
    pub options: ParseOptions,
    /// Text-mode-only caps (limits).
    pub limits: TextParseLimits,
    /// Text-mode parse mode (Strict vs recovery-enabled).
    pub mode: TextParseMode,
    /// Report the farthest accepting byte column reached by local lexing.
    pub collect_accepted_prefix: bool,
}

impl From<ParseOptions> for TextParseOptions {
    fn from(options: ParseOptions) -> Self {
        Self {
            options,
            limits: TextParseLimits::default(),
            mode: TextParseMode::Strict,
            collect_accepted_prefix: false,
        }
    }
}

#[bon]
impl TextParseOptions {
    #[builder]
    /// Create a [`TextParseOptions`] value.
    ///
    /// Prefer using [`TextParseOptions::builder`] for ergonomic construction.
    pub const fn new(
        #[builder(default = true)] return_forest: bool,
        #[builder(default = true)] compute_parse_count: bool,
        #[builder(default = false)] return_chart: bool,
        #[builder(default = false)] collect_stats: bool,
        #[cfg(feature = "events")]
        #[builder(default = false)]
        capture_events: bool,
        #[cfg(feature = "events")]
        #[builder(default = false)]
        return_trace: bool,
        #[builder(default = TextParseMode::Strict)] mode: TextParseMode,
        #[builder(default = false)] collect_accepted_prefix: bool,
        max_tokens_per_position: Option<usize>,
        max_tokens_total: Option<usize>,
        max_active_positions: Option<usize>,
    ) -> Self {
        Self {
            options: ParseOptions {
                return_forest,
                compute_parse_count,
                return_chart,
                collect_stats,
                #[cfg(feature = "events")]
                capture_events,
                #[cfg(feature = "events")]
                return_trace,
            },
            limits: TextParseLimits {
                max_tokens_per_position,
                max_tokens_total,
                max_active_positions,
            },
            mode,
            collect_accepted_prefix,
        }
    }
}

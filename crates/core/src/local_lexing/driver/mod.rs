// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

mod text_earley;
mod token_set;

use super::{CompiledLex, LexConfig, TerminalLex, TextParseError};
use crate::Span;
use crate::TokenKind;
use crate::grammar::{Grammar, Symbol};
use crate::parser::{ParseError, ParseResult, TextParseMode, TextParseOptions};
use std::sync::Arc;

#[cfg(feature = "events")]
use crate::trace::TraceFormatter;

#[allow(clippy::too_many_lines)]
pub fn parse_text_unbounded<K>(
    grammar: &Arc<Grammar<K>>,
    input: &str,
    lexer: &mut impl TerminalLex<K>,
    selector: &mut impl super::Selector<K>,
    lex: &LexConfig<K>,
    options: TextParseOptions,
) -> Result<ParseResult<K>, TextParseError<K>>
where
    K: TokenKind,
{
    let compiled = CompiledLex::compile(grammar, lex)?;
    let start = grammar.start;

    let common = options.options;
    let text_limits = options.limits;

    #[cfg(feature = "events")]
    let capture_events = common.capture_events || common.return_trace;

    let use_sppf = common.return_forest || common.compute_parse_count;
    let limits = text_earley::TextLimits::new(
        text_limits.max_tokens_per_position,
        text_limits.max_tokens_total,
        text_limits.max_active_positions,
    );

    let strict_flags = {
        let flags = text_earley::TextEarleyFlags::new(
            use_sppf, false, // allow_epsilon
            false, // enable_error_tier
        );
        #[cfg(feature = "events")]
        let flags = flags.with_capture_events(capture_events);
        flags
    };

    let mut earley = text_earley::TextEarley::new(
        grammar.clone(),
        input,
        lexer,
        selector,
        compiled.clone(),
        limits,
        strict_flags,
    );
    let accepted_a = earley.recognize()?;

    if options.mode == TextParseMode::RecoveryEnabled && !accepted_a {
        let recovery_flags = {
            let flags = text_earley::TextEarleyFlags::new(
                use_sppf, true, // allow_epsilon
                true, // enable_error_tier
            );
            #[cfg(feature = "events")]
            let flags = flags.with_capture_events(capture_events);
            flags
        };

        earley = text_earley::TextEarley::new(
            grammar.clone(),
            input,
            lexer,
            selector,
            compiled,
            limits,
            recovery_flags,
        );
    }

    let accepted = if options.mode == TextParseMode::RecoveryEnabled && !accepted_a {
        earley.recognize()?
    } else {
        accepted_a
    };

    let error = (!accepted).then(|| ParseError::from_text_rejection(earley.rejection_info()));

    let stats = if common.collect_stats {
        Some(earley.stats())
    } else {
        None
    };

    let start_pos = earley.start_pos();
    let accepted_prefix_end = options
        .collect_accepted_prefix
        .then(|| earley.farthest_accepted_position())
        .flatten();

    let artifacts = earley.into_artifacts();
    let forest = artifacts.sppf;

    let parse_count = if common.compute_parse_count {
        let root_sym = Symbol::N(start);
        let span = Span::new(start_pos, input.len());
        Some(
            forest
                .root_span(root_sym, span)
                .map_or(crate::forest::ParseCount::Zero, |root_id| {
                    forest.parse_count(root_id)
                }),
        )
    } else {
        None
    };

    #[cfg(feature = "events")]
    let (events_opt, trace_opt) = {
        if capture_events {
            let trace = if common.return_trace {
                Some(TraceFormatter::from_events(&artifacts.events, grammar))
            } else {
                None
            };
            (Some(artifacts.events), trace)
        } else {
            (None, None)
        }
    };

    let forest_opt = if common.return_forest {
        Some(forest)
    } else {
        None
    };

    Ok(ParseResult {
        accepted,
        parsed_span: Span::new(start_pos, input.len()),
        accepted_prefix_end,
        parse_count,
        forest: forest_opt,
        error,
        chart: None,
        #[cfg(feature = "events")]
        events: events_opt,
        #[cfg(feature = "events")]
        trace: trace_opt,
        stats,
    })
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use earley_parsing_core::{
    forest::Traversal,
    grammar::Symbol,
    parser::{ChartItem, ParseOptions, Parser},
    test_util::Tok,
    trace::TraceColumn,
};
use leptos::prelude::*;

use crate::grammar::GrammarChoice;

#[derive(Clone, Debug)]
pub struct ParseResult {
    pub accepted: bool,
    #[allow(dead_code)]
    pub error: Option<String>,
    pub sppf: String,
    pub mermaid: Option<String>,

    /// Mermaid diagrams for the first few parse trees (for ambiguous parses).
    #[allow(dead_code)]
    pub mermaids: Option<Vec<String>>,

    /// Number of parse trees enumerated (capped at LIMIT).
    #[allow(dead_code)]
    pub parse_count: Option<usize>,

    #[allow(dead_code)]
    pub chart: Vec<Vec<ChartItem>>,

    #[allow(dead_code)]
    pub trace: Option<Vec<TraceColumn>>,
}

/// Simple token-based lexer that splits input by whitespace and maps to tokens
fn lex(input: &str) -> Vec<Tok> {
    input
        .split_whitespace()
        .filter_map(|token| match token {
            "id" => Some(Tok::Id),
            "+" => Some(Tok::Plus),
            "*" => Some(Tok::Times),
            "(" => Some(Tok::LParen),
            ")" => Some(Tok::RParen),
            "A" => Some(Tok::A),
            "B" => Some(Tok::B),
            "C" => Some(Tok::C),
            "D" => Some(Tok::D),
            "." => Some(Tok::Dot),
            _ => None, // Skip unrecognized tokens
        })
        .collect()
}

/// Create a server action for parsing input with a given grammar
#[allow(clippy::excessive_nesting)]
pub fn create_parse_action() -> Action<(GrammarChoice, String), ParseResult> {
    Action::new(|(grammar_choice, input): &(GrammarChoice, String)| {
        let grammar_choice = grammar_choice.clone();
        let input = input.clone();

        async move {
            let grammar = grammar_choice.grammar();
            let tokens = lex(&input);

            let options = ParseOptions::builder()
                .return_chart(true)
                .capture_events(true)
                .return_trace(true)
                .build();

            let result = Parser::new(grammar.clone()).parse(&tokens, options);
            let accepted = result.accepted;
            let error = result.error.as_ref().map(ToString::to_string);

            const LIMIT: usize = 50;

            let (sppf_debug, mermaid_single, mermaids_vec, parse_count) =
                if let Some(forest) = result.forest.as_ref() {
                    if accepted {
                        let root_sym = Symbol::N(grammar.start);
                        let n = tokens.len();

                        if let Some(root_id) = forest.root(root_sym, n) {
                            // Enumerate parse trees up to LIMIT
                            let traversal = Traversal::new(forest, root_id);
                            let mut diagrams = Vec::new();
                            for tree in traversal.take(LIMIT) {
                                diagrams.push(tree.to_mermaid(&grammar));
                            }

                            let first_mermaid = diagrams.first().cloned();
                            let count = diagrams.len();

                            (
                                format!("{forest:#?}"),
                                first_mermaid,
                                if diagrams.is_empty() {
                                    None
                                } else {
                                    Some(diagrams)
                                },
                                Some(count),
                            )
                        } else {
                            (format!("{forest:#?}"), None, None, None)
                        }
                    } else {
                        (format!("{forest:#?}"), None, None, None)
                    }
                } else {
                    ("<no forest>".to_string(), None, None, None)
                };

            let chart = result.chart.unwrap_or_default();
            let trace = result.trace.map(|trace| trace.columns);

            ParseResult {
                accepted,
                error,
                sppf: sppf_debug,
                mermaid: mermaid_single,
                mermaids: mermaids_vec,
                parse_count,
                chart,
                trace,
            }
        }
    })
}

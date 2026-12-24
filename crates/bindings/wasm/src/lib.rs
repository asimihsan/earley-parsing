// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use earley_parsing_core::{
    forest::Traversal,
    grammar::{Grammar, GrammarBuilder, Symbol},
    parser::{ParseOptions, Parser},
    test_util::Tok,
};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

// Set panic hook for better debugging
#[cfg(feature = "console_error_panic_hook")]
#[wasm_bindgen(start)]
pub fn main() {
    console_error_panic_hook::set_once();
}

/// Options for the recognize function.
#[wasm_bindgen]
#[derive(Debug)]
pub struct RecognizeOptions {
    return_mermaid: bool,
    return_chart: bool,
    max_trees: u32,
}

#[wasm_bindgen]
impl RecognizeOptions {
    #[wasm_bindgen(constructor)]
    pub fn new() -> RecognizeOptions {
        RecognizeOptions {
            return_mermaid: true,
            return_chart: false,
            max_trees: 1,
        }
    }

    #[wasm_bindgen(getter)]
    pub fn return_mermaid(&self) -> bool {
        self.return_mermaid
    }

    #[wasm_bindgen(setter)]
    pub fn set_return_mermaid(&mut self, value: bool) {
        self.return_mermaid = value;
    }

    #[wasm_bindgen(getter)]
    pub fn return_chart(&self) -> bool {
        self.return_chart
    }

    #[wasm_bindgen(setter)]
    pub fn set_return_chart(&mut self, value: bool) {
        self.return_chart = value;
    }

    #[wasm_bindgen(getter)]
    pub fn max_trees(&self) -> u32 {
        self.max_trees
    }

    #[wasm_bindgen(setter)]
    pub fn set_max_trees(&mut self, value: u32) {
        self.max_trees = value;
    }
}

impl Default for RecognizeOptions {
    fn default() -> Self {
        Self::new()
    }
}

/// Result from the recognize function.
#[wasm_bindgen]
pub struct RecognizeResult {
    accepted: bool,
    error: Option<String>,
    mermaid: Option<String>,
    chart: Option<String>,
    events: JsValue,
    trace: JsValue,
}

#[wasm_bindgen]
impl RecognizeResult {
    #[wasm_bindgen(getter)]
    pub fn accepted(&self) -> bool {
        self.accepted
    }

    #[wasm_bindgen(getter)]
    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn mermaid(&self) -> Option<String> {
        self.mermaid.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn chart(&self) -> Option<String> {
        self.chart.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn events(&self) -> JsValue {
        self.events.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn trace(&self) -> JsValue {
        self.trace.clone()
    }
}

/// Very naïve lexer for demonstration: one char per token.
fn tokenize(input: &str) -> Vec<Tok> {
    input
        .chars()
        .filter_map(|c| match c {
            'A' | 'a' => Some(Tok::A),
            'B' | 'b' => Some(Tok::B),
            'C' | 'c' => Some(Tok::C),
            'D' | 'd' => Some(Tok::D),
            '(' => Some(Tok::LParen),
            ')' => Some(Tok::RParen),
            '+' => Some(Tok::Plus),
            '*' => Some(Tok::Star),
            'i' | 'I' => Some(Tok::Id), // placeholder for identifier
            ' ' | '\t' | '\n' => None,  // skip whitespace
            _ => Some(Tok::Id),         // treat unknown chars as identifiers for now
        })
        .collect()
}

/// Create a simple demo grammar for testing.
/// This is a placeholder - in the future this could be parameterized.
fn demo_grammar() -> Arc<Grammar<Tok>> {
    // Simple grammar: S → 'A' | 'B' | S '+' S
    let mut builder = GrammarBuilder::new("S")
        .unwrap_or_else(|error| panic!("demo GrammarBuilder creation failed: {error}"));
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::A)])
        .alt([Symbol::T(Tok::B)])
        .alt([Symbol::N(s), Symbol::T(Tok::Plus), Symbol::N(s)]);
    let grammar = builder
        .build()
        .unwrap_or_else(|error| panic!("demo grammar build failed: {error}"));
    Arc::new(grammar)
}

/// Main WASM entry point: recognize input string with given options.
#[wasm_bindgen]
pub fn recognize(input: &str, opts: RecognizeOptions) -> Result<RecognizeResult, JsValue> {
    // 0. Tokenize input using naïve lexer
    let tokens = tokenize(input);

    // 1. Create demo grammar (placeholder)
    let grammar = demo_grammar();

    // 2. Parse with event capture enabled for trace reconstruction
    let options = ParseOptions::builder()
        .return_chart(opts.return_chart)
        .capture_events(true)
        .return_trace(true)
        .build();
    let result = Parser::new(grammar.clone()).parse(&tokens, options);

    // 3. Collect results based on options
    let mermaid = if opts.return_mermaid {
        let forest = result.forest.as_ref().expect("forest");
        let root = forest.root(Symbol::N(grammar.start), tokens.len());
        Some(
            root.and_then(|root_id| Traversal::new(forest, root_id).next())
                .map(|tree| tree.to_mermaid(&grammar))
                .unwrap_or_else(|| "graph TD\n    root[\"No valid parse tree\"]".to_string()),
        )
    } else {
        None
    };

    let chart = if opts.return_chart {
        result
            .chart
            .as_ref()
            .map(|snapshot| format!("{snapshot:#?}"))
    } else {
        None
    };

    // 4. Serialize events + trace
    let events = result.events.as_ref().expect("events should be captured");
    let events_json = serde_wasm_bindgen::to_value(events)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialise events: {e}")))?;

    let empty_trace: Vec<earley_parsing_core::trace::TraceColumn> = Vec::new();
    let trace_columns = result
        .trace
        .as_ref()
        .map(|trace| &trace.columns)
        .unwrap_or(&empty_trace);
    let trace_json = serde_wasm_bindgen::to_value(trace_columns)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialise trace: {e}")))?;

    Ok(RecognizeResult {
        accepted: result.accepted,
        error: result.error.as_ref().map(ToString::to_string),
        mermaid,
        chart,
        events: events_json,
        trace: trace_json,
    })
}

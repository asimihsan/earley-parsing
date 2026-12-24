// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Components module – re-export individual Leptos view components.

mod chart_table;
mod grammar_selector;
mod input_section;
mod trace_table;
mod tree_scrubber;

pub use chart_table::ChartTable;
pub use grammar_selector::GrammarSelector;
pub use input_section::InputSection;
pub use trace_table::TraceTable;
#[allow(unused_imports)]
pub use tree_scrubber::TreeScrubber;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/mermaid_helper.mjs")]
extern "C" {
    #[wasm_bindgen(js_name = renderMermaid)]
    pub fn render_mermaid(code: &str);
}

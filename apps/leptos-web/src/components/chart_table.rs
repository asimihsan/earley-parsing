// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use leptos::prelude::*;

use earley_parsing_core::parser::{ChartItem, ChartPhase};

#[component]
pub fn ChartTable(chart: Vec<Vec<ChartItem>>) -> impl IntoView {
    view! {
        <div class="section-wrapper">
            <h2 class="heading-section">"Earley Chart"</h2>
            <div class="scroll-container">
                <table class="data-table">
                    <thead>
                        <tr>
                            <th class="table-header-left">"k"</th>
                            {(0..chart.len())
                                .map(|i| {
                                    view! { <th class="table-header-center">{i}</th> }
                                })
                                .collect_view()}
                        </tr>
                    </thead>
                    <tbody>
                        {if chart.is_empty() {
                            view! {
                                <tr>
                                    <td class="table-cell" colspan="100%">
                                        "No chart data available"
                                    </td>
                                </tr>
                            }
                                .into_any()
                        } else {
                            let max_items = chart.iter().map(|col| col.len()).max().unwrap_or(0);
                            (0..max_items)
                                .map(|row_idx| {
                                    view! {
                                        <tr>
                                            <td class="table-cell-mono">
                                                {if row_idx == 0 { "0".to_string() } else { "".to_string() }}
                                            </td>
                                            {chart
                                                .iter()
                                                .map(|column| {
                                                    let item_view = if let Some(item) = column.get(row_idx) {
                                                        let phase_class = match item.phase {
                                                            ChartPhase::Complete => "phase-complete",
                                                            ChartPhase::Scan => "phase-scan",
                                                            ChartPhase::Predict => "phase-predict",
                                                        };
                                                        view! { <span class=phase_class>{item.text.clone()}</span> }
                                                    } else {
                                                        view! { <span class="text-muted">{"".to_string()}</span> }
                                                    };
                                                    view! { <td class="table-cell">{item_view}</td> }
                                                })
                                                .collect_view()}
                                        </tr>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }}
                    </tbody>
                </table>
            </div>
            <div class="legend-container">
                <div class="legend-items">
                    <span><span class="phase-complete">"●"</span>" Complete"</span>
                    <span><span class="phase-scan">"●"</span>" Scan"</span>
                    <span><span class="phase-predict">"●"</span>" Predict"</span>
                </div>
            </div>
        </div>
    }
}

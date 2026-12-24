// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use leptos::prelude::*;

use earley_parsing_core::trace::TraceColumn;

#[component]
pub fn TraceTable(trace: Vec<TraceColumn>) -> impl IntoView {
    view! {
        <div class="section-wrapper">
            <h2 class="heading-section">"Parsing Trace"</h2>
            <div class="scroll-container">
                <table class="data-table" role="table">
                    <thead>
                        <tr>
                            <th class="table-header-left" scope="col">"Set"</th>
                            <th class="table-header-left" scope="col">"Item"</th>
                            <th class="table-header-center" scope="col">"Pos"</th>
                            <th class="table-header-left" scope="col">"Reason"</th>
                            <th class="table-header-center" scope="col">"Step #"</th>
                        </tr>
                    </thead>
                    <tbody>
                        {if trace.is_empty() {
                            view! {
                                <tr>
                                    <td class="table-cell" colspan="5">"No trace data available"</td>
                                </tr>
                            }
                                .into_any()
                        } else {
                            trace
                                .into_iter()
                                .flat_map(|column| {
                                    let mut rows = Vec::new();
                                    for (idx, entry) in column.entries.into_iter().enumerate() {
                                        let from_text = if entry.from_steps.is_empty() {
                                            String::new()
                                        } else {
                                            format!(
                                                " (from {})",
                                                entry
                                                    .from_steps
                                                    .iter()
                                                    .map(|s| s.to_string())
                                                    .collect::<Vec<_>>()
                                                    .join(", "),
                                            )
                                        };
                                        let data_phase = if entry.reason.contains("initial") {
                                            "initial"
                                        } else if entry.reason.contains("predict") {
                                            "predict"
                                        } else if entry.reason.contains("scan") {
                                            "scan"
                                        } else if entry.reason.contains("complete") {
                                            "complete"
                                        } else {
                                            "done"
                                        };
                                        let set_display = if idx == 0 {
                                            format!("I{}", column.index)
                                        } else {
                                            String::new()
                                        };
                                        rows.push(view! {
                                            <tr data-phase=data_phase>
                                                <td class="table-cell-bold">{set_display}</td>
                                                <td class="table-cell">{entry.item_text}</td>
                                                <td class="table-cell-mono">{entry.position.to_string()}</td>
                                                <td class="table-cell">{entry.reason}</td>
                                                <td class="table-cell-mono">{format!("{}{}", entry.step_number, from_text)}</td>
                                            </tr>
                                        });
                                    }
                                    rows
                                })
                                .collect_view()
                                .into_any()
                        }}
                    </tbody>
                </table>
            </div>
        </div>
    }
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use leptos::prelude::*;
use leptos_meta::*;

use crate::components::{
    ChartTable, GrammarSelector, InputSection, TraceTable, TreeScrubber, render_mermaid,
};
use crate::grammar::GrammarChoice;
use crate::parser::create_parse_action;

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    let (selected_grammar, set_selected_grammar) = signal(GrammarChoice::Arithmetic);
    let (input, set_input) = signal(GrammarChoice::Arithmetic.example_input().to_string());
    let (result, set_result) = signal(None);
    // Index of the currently viewed parse tree when multiple parses are available.
    let (tree_idx, set_tree_idx) = signal(0usize);

    let parse_action = create_parse_action();

    let source_url = option_env!("EARLEY_SOURCE_REVISION").map_or_else(
        || "https://github.com/asimihsan/earley-parsing".to_owned(),
        |revision| format!("https://github.com/asimihsan/earley-parsing/tree/{revision}"),
    );

    Effect::new(move |_| {
        if let Some(value) = parse_action.value().get() {
            set_result.set(Some(value));
            // Reset tree index whenever a new parse result arrives.
            set_tree_idx.set(0);
        }
    });

    let example_input = move || selected_grammar.get().example_input().to_string();

    // Update input when grammar changes
    Effect::new(move |_| {
        set_input.set(example_input());
    });

    let dispatch_parse = move || {
        parse_action.dispatch((selected_grammar.get(), input.get()));
    };

    // Effect to render Mermaid diagrams when result changes
    Effect::new(move |_| {
        let has_diagram = result
            .get()
            .as_ref()
            .map(|r| {
                if r.mermaids.as_ref().map(|v| !v.is_empty()).unwrap_or(false) {
                    true
                } else {
                    r.mermaid.is_some()
                }
            })
            .unwrap_or(false);

        if has_diagram {
            let res = result.get().unwrap();
            let code = if let Some(ref vec) = res.mermaids {
                vec.get(tree_idx.get())
                    .cloned()
                    .unwrap_or_else(|| vec[0].clone())
            } else {
                res.mermaid.clone().unwrap()
            };
            render_mermaid(&code);
        }
    });

    view! {
        <Title text="Earley Parser Demo" />
        <main>
            <div class="app-container">
                <div class="content-wrapper">
                    <h1 class="heading-primary">Earley Parser</h1>

                    <div class="single-column-layout">
                        <details open>
                            <summary class="section-summary">Grammar</summary>
                            <div class="section-content">
                                <GrammarSelector
                                    selected_grammar=selected_grammar
                                    set_selected_grammar=set_selected_grammar
                                />
                            </div>
                        </details>

                        <details open>
                            <summary class="section-summary">Input</summary>
                            <div class="section-content">
                                <InputSection
                                    input=input
                                    set_input=set_input
                                    on_parse=dispatch_parse
                                />
                            </div>
                        </details>

                        <details open>
                            <summary class="section-summary">Parse Result</summary>
                            <div class="section-content">
                                {move || {
                                    match result.get() {
                                        Some(res) => {
                                            let (status_class, status_label, error_view) = if res
                                                .accepted
                                            {
                                                ("status-accepted", "✅ Input accepted", None)
                                            } else {
                                                let error_view = res
                                                    .error
                                                    .as_ref()
                                                    .map(|err| {
                                                        view! { <div class="error-details">{err.clone()}</div> }
                                                    });
                                                ("status-rejected", "❌ Input rejected", error_view)
                                            };

                                            view! {
                                                <div class="status">
                                                    <div class=status_class>{status_label}</div>
                                                    {error_view}
                                                </div>
                                            }
                                                .into_any()
                                        }
                                        None => {
                                            view! {
                                                <div class="status-pending">"No parsing result yet"</div>
                                            }
                                                .into_any()
                                        }
                                    }
                                }}
                                {move || {
                                    result
                                        .get()
                                        .map(|res| {
                                            if let Some(ref vec) = res.mermaids {
                                                view! {
                                                    <TreeScrubber
                                                        mermaids=vec.clone()
                                                        tree_idx=tree_idx
                                                        set_tree_idx=set_tree_idx
                                                    />
                                                }
                                                    .into_any()
                                            } else if let Some(ref code) = res.mermaid {
                                                view! {
                                                    <pre
                                                        class="mermaid mermaid-container"
                                                        data-raw=code.clone()
                                                    />
                                                }
                                                    .into_any()
                                            } else {
                                                view! { <div></div> }.into_any()
                                            }
                                        })
                                }}
                            </div>
                        </details>

                        <details open>
                            <summary class="section-summary">Parsing Trace</summary>
                            <div class="section-content">
                                {move || {
                                    if let Some(res) = result.get() {
                                        if let Some(trace) = res.trace {
                                            view! {
                                                <div class="scroll-container">
                                                    <TraceTable trace />
                                                </div>
                                            }
                                                .into_any()
                                        } else {
                                            view! {
                                                <div class="status-pending">"No trace data available"</div>
                                            }
                                                .into_any()
                                        }
                                    } else {
                                        view! {
                                            <div class="status-pending">
                                                "Run a parse to see the trace"
                                            </div>
                                        }
                                            .into_any()
                                    }
                                }}
                            </div>
                        </details>

                        <details>
                            <summary class="section-summary">Earley Chart</summary>
                            <div class="section-content">
                                {move || {
                                    if let Some(res) = result.get() {
                                        view! { <ChartTable chart=res.chart /> }.into_any()
                                    } else {
                                        view! {
                                            <div class="status-pending">
                                                "Run a parse to see the chart"
                                            </div>
                                        }
                                            .into_any()
                                    }
                                }}
                            </div>
                        </details>

                        <details>
                            <summary class="section-summary">SPPF Debug</summary>
                            <div class="section-content">
                                <div class="card-large">
                                    <pre>{move || result.get().map_or_default(|r| r.sppf)}</pre>
                                </div>
                            </div>
                        </details>
                    </div>
                    <footer>
                        <p>
                            <a href=source_url>"Source code"</a>
                            " · "
                            <a href="./LICENSE">"Earley Parsing license (MPL 2.0)"</a>
                        </p>
                        <p>
                            "Third-party notices: "
                            <a href="./notices/rust.txt">"Rust dependencies"</a>
                            " · "
                            <a href="./notices/rust-stdlib.html">"Rust standard library"</a>
                            " · "
                            <a href="./notices/tailwindcss.txt">"Tailwind CSS"</a>
                            " · "
                            <a href="./mermaidjs-12.4.1/BUNDLED_DEPENDENCY_NOTICES.txt">"Mermaid dependencies"</a>
                            " · "
                            <a href="./mermaidjs-12.4.1/ELK-NOTICE.md">"Eclipse Layout Kernel"</a>
                        </p>
                    </footer>
                </div>
            </div>
        </main>
    }
}

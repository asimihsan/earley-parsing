// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use leptos::prelude::*;

#[component]
pub fn TreeScrubber(
    mermaids: Vec<String>,
    tree_idx: ReadSignal<usize>,
    set_tree_idx: WriteSignal<usize>,
) -> impl IntoView {
    let total = mermaids.len();

    view! {
        <div class="tree-scrubber">
            <div class="scrubber-controls">
                <button
                    class="btn-secondary"
                    disabled=move || tree_idx.get() == 0
                    on:click=move |_| {
                        if tree_idx.get() > 0 {
                            set_tree_idx.update(|i| *i -= 1);
                        }
                    }
                >
                    "Prev"
                </button>
                <span class="scrubber-indicator">
                    {move || format!("{} / {}", tree_idx.get() + 1, total)}
                </span>
                <button
                    class="btn-secondary"
                    disabled=move || tree_idx.get() + 1 == total
                    on:click=move |_| {
                        if tree_idx.get() + 1 < total {
                            set_tree_idx.update(|i| *i += 1);
                        }
                    }
                >
                    "Next"
                </button>
            </div>
            <pre
                class="mermaid mermaid-container"
                data-raw={move || {
                    mermaids
                        .get(tree_idx.get())
                        .cloned()
                        .unwrap_or_else(|| mermaids[0].clone())
                }}
            />
        </div>
    }
}

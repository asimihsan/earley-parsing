// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use leptos::prelude::*;

#[component]
pub fn InputSection(
    input: ReadSignal<String>,
    set_input: WriteSignal<String>,
    on_parse: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <div>
            <h2 class="heading-section-spaced">"Input"</h2>
            <textarea
                class="textarea-input"
                placeholder="Enter tokens like: id+id*id"
                on:input=move |ev| set_input.set(event_target_value(&ev))
                prop:value=input
            ></textarea>
            <button class="btn-primary" on:click=move |_| on_parse()>"Parse"</button>
        </div>
    }
}

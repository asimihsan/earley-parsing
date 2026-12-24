// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use leptos::prelude::*;

use crate::grammar::GrammarChoice;

#[component]
pub fn GrammarSelector(
    selected_grammar: ReadSignal<GrammarChoice>,
    set_selected_grammar: WriteSignal<GrammarChoice>,
) -> impl IntoView {
    view! {
        <div>
            <h2 class="heading-section">"Grammar"</h2>
            <select
                class="select-input"
                on:change=move |ev| {
                    let choice = event_target_value(&ev);
                    set_selected_grammar.set(GrammarChoice::from_str(&choice));
                }
            >
                {GrammarChoice::all_choices()
                    .into_iter()
                    .map(|choice| {
                        let is_selected = choice == selected_grammar.get_untracked();
                        view! {
                            <option value=choice.to_value() selected=is_selected>
                                {choice.to_string()}
                            </option>
                        }
                    })
                    .collect_view()}
            </select>
            <div class="card-compact">
                <pre>{move || selected_grammar.get().grammar().to_ebnf()}</pre>
            </div>
        </div>
    }
}

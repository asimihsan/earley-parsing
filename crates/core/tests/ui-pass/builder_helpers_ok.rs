#![allow(unused_imports, unused_variables)]
// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0


use earley_parsing_core::{rules, GrammarBuilder};
use earley_parsing_core::test_util::Tok;

fn main() {
    let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
    let s = builder.start();
    let item = builder.nt("Item").unwrap();
    let items = builder.nt("Items").unwrap();

    // Mix the `rules!` macro with builder helpers in the same grammar.
    rules! { builder;
        s => items ;
        item => (Tok::A) ;
    }

    builder.sep_by0(items, item, &Tok::B);

    let _grammar = builder.build().unwrap();
}

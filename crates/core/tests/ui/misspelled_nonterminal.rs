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
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();

    rules! { builder;
        s => s (Tok::A) misspelled ;
    }
}

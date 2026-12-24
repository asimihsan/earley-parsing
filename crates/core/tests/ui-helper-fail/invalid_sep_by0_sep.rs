#![allow(unused_imports, unused_variables)]
// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0


use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::test_util::Tok;

fn main() {
    let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
    let list = builder.start();
    let item = builder.nt("Item").unwrap();

    builder.sep_by0(list, item, 123);
}

// Copyright 2026 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{GrammarBuilder, ParseOptions, Parser, Symbol};

fn main() {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    let grammar = builder.build().unwrap();

    let parser = Parser::new(grammar);
    let result = parser.parse(&[Tok::A], ParseOptions::builder().collect_stats(true).build());
    let stats = result.stats.unwrap();

    let _ = stats.lex_calls;
}

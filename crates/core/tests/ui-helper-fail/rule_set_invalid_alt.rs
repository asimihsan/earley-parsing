// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::unwrap_used)]

use earley_parsing_core::{GrammarBuilder, rule_set};
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    A,
}

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn main() {
    let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
    let s = builder.start();

    // Intentional malformed rule_set! syntax (missing [] alternative blocks).
    rule_set!(builder, s => Tok::A);
}

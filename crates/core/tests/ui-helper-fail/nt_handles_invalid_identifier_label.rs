// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::unwrap_used)]

use earley_parsing_core::{GrammarBuilder, nt_handles};
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Id,
}

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn main() {
    let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();

    // Intentional malformed identifier-label declaration: missing label identifier.
    nt_handles!(builder;
        expr => Expr,
        term =>,
    );

    let _ = builder.build().unwrap();
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::unwrap_used)]

use earley_parsing_core::{GrammarBuilder, nt_handles, rules};
use std::error::Error;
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

fn main() -> Result<(), Box<dyn Error>> {
    let mut builder = GrammarBuilder::<Tok>::new("S")?;
    let s = builder.start();
    nt_handles!(builder; expr => "Expr");

    rules! { builder;
        s => expr ;
        expr => missing ;
    }

    Ok(())
}

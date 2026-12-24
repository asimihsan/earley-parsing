// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::unwrap_used)]

use earley_parsing_core::{GrammarBuilder, internal_nts, n, nt_handles, rule_set, rules, t};
use std::error::Error;
use std::fmt::{self, Display};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Id,
    Plus,
}

impl Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut builder = GrammarBuilder::<Tok>::new("Expr")?;
    let expr = builder.start();

    nt_handles!(builder; term => "Term", factor => "Factor");
    internal_nts!(builder; expr_tail);

    // rule_set! + t!/n! helpers.
    rule_set!(builder, expr => [n!(term), n!(expr_tail)]);
    rule_set!(
        builder,
        expr_tail => [t!(Tok::Plus), n!(factor)] | []
    );

    // `rules!` and raw builder chaining still work in the same fragment.
    rules! { builder;
        term => factor ;
    }
    builder.rule(factor).rhs([t!(Tok::Id)]);

    let _grammar = builder.build()?;
    Ok(())
}

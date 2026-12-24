// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::unwrap_used)]

use earley_parsing_core::{GrammarBuilder, Symbol, internal_nts, nt_handles};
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

    nt_handles!(builder;
        term => Term,
        factor => Factor,
    );
    internal_nts!(builder; expr_tail, maybe_sep);

    builder.rule(expr).rhs([Symbol::N(term), Symbol::N(expr_tail)]);
    builder
        .rule(expr_tail)
        .rhs([Symbol::T(Tok::Plus), Symbol::N(factor)])
        .alt([]);

    builder.rule(term).rhs([Symbol::N(factor)]);
    builder
        .rule(factor)
        .rhs([Symbol::T(Tok::Id)])
        .alt([Symbol::N(maybe_sep)]);

    builder.rule(maybe_sep).rhs([]);

    let _grammar = builder.build()?;
    Ok(())
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Expression atom grammar fragments.

use crate::grammar::expr::ExprFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define atom productions for the expression grammar.
pub fn define_atoms(builder: &mut GrammarBuilder<PklParseTok>, fragments: &ExprFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.atom)
        .rhs([Symbol::N(fragments.string_literal)])
        .alt([t(PklTok::Int)])
        .alt([t(PklTok::Hex)])
        .alt([t(PklTok::Bin)])
        .alt([t(PklTok::Oct)])
        .alt([t(PklTok::Float)])
        .alt([t(PklTok::True)])
        .alt([t(PklTok::False)])
        .alt([t(PklTok::Null)])
        .alt([t(PklTok::This)])
        .alt([t(PklTok::Outer)])
        .alt([t(PklTok::Module)])
        .alt([t(PklTok::Identifier)])
        .alt([
            Symbol::N(fragments.lparen_any),
            Symbol::N(fragments.expr),
            t(PklTok::RParen),
        ]);
}

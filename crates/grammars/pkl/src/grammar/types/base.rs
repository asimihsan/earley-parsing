// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Base type grammar fragments.

use crate::grammar::types::TypeFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define base type productions (primary + nullable).
pub fn define_base(builder: &mut GrammarBuilder<PklParseTok>, fragments: &TypeFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.type_nullable)
        .rhs([Symbol::N(fragments.type_primary), t(PklTok::Question)])
        .alt([Symbol::N(fragments.type_primary)]);

    builder
        .rule(fragments.type_primary)
        .rhs([t(PklTok::Identifier), Symbol::N(fragments.type_args_opt)]);
}

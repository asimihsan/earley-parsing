// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Type argument grammar fragments.

use crate::grammar::types::TypeFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define type argument productions (`<...>`).
pub fn define_args(builder: &mut GrammarBuilder<PklParseTok>, fragments: &TypeFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.type_args_opt)
        .rhs([
            t(PklTok::Lt),
            Symbol::N(fragments.type_),
            Symbol::N(fragments.type_args_tail),
            t(PklTok::Gt),
        ])
        .alt([]);

    builder
        .rule(fragments.type_args_tail)
        .rhs([
            t(PklTok::Comma),
            Symbol::N(fragments.type_),
            Symbol::N(fragments.type_args_tail),
        ])
        .alt([]);
}

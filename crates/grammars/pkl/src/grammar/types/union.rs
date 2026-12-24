// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Union type grammar fragments.

use crate::grammar::types::TypeFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define union type productions (including default marker `*`).
pub fn define_union(builder: &mut GrammarBuilder<PklParseTok>, fragments: &TypeFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.type_)
        .rhs([Symbol::N(fragments.type_union_has_default)])
        .alt([Symbol::N(fragments.type_union)]);

    builder
        .rule(fragments.type_union)
        .rhs([
            Symbol::N(fragments.type_union),
            t(PklTok::Union),
            Symbol::N(fragments.type_nullable),
        ])
        .alt([Symbol::N(fragments.type_nullable)]);

    builder
        .rule(fragments.default_type)
        .rhs([t(PklTok::Star), Symbol::N(fragments.type_nullable)]);

    builder
        .rule(fragments.type_union_has_default)
        .rhs([
            Symbol::N(fragments.type_union_has_default),
            t(PklTok::Union),
            Symbol::N(fragments.type_nullable),
        ])
        .alt([
            Symbol::N(fragments.type_union),
            t(PklTok::Union),
            Symbol::N(fragments.default_type),
        ])
        .alt([
            Symbol::N(fragments.default_type),
            t(PklTok::Union),
            Symbol::N(fragments.type_union),
        ]);
}

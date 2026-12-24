// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Module member header grammar fragments.

use crate::grammar::module::ModuleFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define productions for member headers (doc comments, modifiers).
pub fn define_headers(builder: &mut GrammarBuilder<PklParseTok>, fragments: &ModuleFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.member_header_opt)
        .rhs([Symbol::N(fragments.member_header)])
        .alt([]);

    builder
        .rule(fragments.member_header)
        .rhs([t(PklTok::DocComment)]);
}

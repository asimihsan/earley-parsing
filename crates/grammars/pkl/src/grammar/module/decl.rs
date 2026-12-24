// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Module declaration grammar fragments.

use crate::grammar::module::ModuleFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define productions for module declarations and qualified identifiers.
pub fn define_decl(builder: &mut GrammarBuilder<PklParseTok>, fragments: &ModuleFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder.rule(fragments.module_decl).rhs([
        t(PklTok::Module),
        Symbol::N(fragments.qualified_ident),
        Symbol::N(fragments.import_opt),
        Symbol::N(fragments.amends_opt),
    ]);

    builder.rule(fragments.qualified_ident).rhs([
        t(PklTok::Identifier),
        Symbol::N(fragments.qualified_ident_tail),
    ]);
    builder
        .rule(fragments.qualified_ident_tail)
        .rhs([
            t(PklTok::Dot),
            t(PklTok::Identifier),
            Symbol::N(fragments.qualified_ident_tail),
        ])
        .alt([]);
}

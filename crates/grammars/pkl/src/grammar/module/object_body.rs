// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Object body grammar fragments.

use crate::grammar::expr::ExprFragments;
use crate::grammar::module::ModuleFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define productions for object bodies.
pub fn define_object_body(
    builder: &mut GrammarBuilder<PklParseTok>,
    fragments: &ModuleFragments,
    expr_fragments: &ExprFragments,
) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder.rule(fragments.object_body).rhs([
        t(PklTok::LBrace),
        Symbol::N(fragments.object_member_list),
        t(PklTok::RBrace),
    ]);

    builder
        .rule(fragments.object_member_list)
        .rhs([
            Symbol::N(fragments.object_member),
            Symbol::N(fragments.object_member_list),
        ])
        .alt([]);

    builder
        .rule(fragments.object_member)
        .rhs([Symbol::N(expr_fragments.expr)]);
}

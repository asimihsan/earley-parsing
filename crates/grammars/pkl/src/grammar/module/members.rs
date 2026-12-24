// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Module member grammar fragments.

use crate::grammar::expr::ExprFragments;
use crate::grammar::module::ModuleFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define productions for the current set of module members.
pub fn define_members(
    builder: &mut GrammarBuilder<PklParseTok>,
    fragments: &ModuleFragments,
    expr_fragments: &ExprFragments,
) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.stmt_list)
        .rhs([Symbol::N(fragments.stmt), Symbol::N(fragments.stmt_list)])
        .alt([]);
    builder
        .rule(fragments.stmt)
        .rhs([Symbol::N(fragments.assign_stmt)]);
    builder.rule(fragments.assign_stmt).rhs([
        Symbol::N(fragments.member_header_opt),
        t(PklTok::Identifier),
        t(PklTok::Assign),
        Symbol::N(expr_fragments.expr),
    ]);
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Module import/amends grammar fragments.

use crate::grammar::expr::ExprFragments;
use crate::grammar::module::ModuleFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define productions for import and amends clauses.
pub fn define_imports(
    builder: &mut GrammarBuilder<PklParseTok>,
    fragments: &ModuleFragments,
    expr_fragments: &ExprFragments,
) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));
    let import_star_opt = builder.internal_nt("import_star_opt");
    let import_alias_opt = builder.internal_nt("import_alias_opt");
    let import_head = builder.internal_nt("import_head");

    builder
        .rule(fragments.import_opt)
        .rhs([Symbol::N(fragments.import_decl)])
        .alt([]);
    builder.rule(import_star_opt).rhs([t(PklTok::Star)]).alt([]);
    builder
        .rule(import_alias_opt)
        .rhs([t(PklTok::As), t(PklTok::Identifier)])
        .alt([]);
    builder
        .rule(import_head)
        .rhs([t(PklTok::Import), Symbol::N(import_star_opt)])
        .alt([t(PklTok::ImportStar)]);
    builder.rule(fragments.import_decl).rhs([
        Symbol::N(import_head),
        Symbol::N(expr_fragments.string_literal),
        Symbol::N(import_alias_opt),
    ]);

    builder
        .rule(fragments.amends_opt)
        .rhs([Symbol::N(fragments.amends_decl)])
        .alt([]);
    builder
        .rule(fragments.amends_decl)
        .rhs([t(PklTok::Amends), Symbol::N(expr_fragments.string_literal)]);
}

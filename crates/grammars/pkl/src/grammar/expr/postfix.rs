// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Postfix expression grammar fragments.

use crate::grammar::expr::ExprFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define postfix productions for the expression grammar.
pub fn define_postfix(builder: &mut GrammarBuilder<PklParseTok>, fragments: &ExprFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));
    let p = |tok| Symbol::T(tok);

    builder.rule(fragments.postfix_suffix).rhs([
        p(PklParseTok::LParenSameLine),
        Symbol::N(fragments.call_args_opt),
        t(PklTok::RParen),
    ]);

    builder
        .rule(fragments.postfix_suffix)
        .alt([
            p(PklParseTok::LBrackSameLine),
            Symbol::N(fragments.expr),
            t(PklTok::RBrack),
        ])
        .alt([t(PklTok::Dot), t(PklTok::Identifier)])
        .alt([t(PklTok::QDot), t(PklTok::Identifier)])
        .alt([t(PklTok::NonNull)]);

    builder
        .rule(fragments.call_args_opt)
        .rhs([Symbol::N(fragments.expr)])
        .alt([]);

    builder
        .rule(fragments.lparen_any)
        .rhs([p(PklParseTok::LParenSameLine)])
        .alt([p(PklParseTok::LParenAfterBreak)]);
}

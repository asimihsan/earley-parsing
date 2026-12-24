// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! String literal grammar fragments.

use crate::grammar::expr::ExprFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::Symbol;

/// Define string literal productions for the expression grammar.
pub fn define_strings(builder: &mut GrammarBuilder<PklParseTok>, fragments: &ExprFragments) {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .rule(fragments.string_piece)
        .rhs([t(PklTok::StringPart)])
        .alt([t(PklTok::StringNewline)])
        .alt([t(PklTok::StringEscapeNewline)])
        .alt([t(PklTok::StringEscapeTab)])
        .alt([t(PklTok::StringEscapeReturn)])
        .alt([t(PklTok::StringEscapeQuote)])
        .alt([t(PklTok::StringEscapeBackslash)])
        .alt([t(PklTok::StringEscapeUnicode)]);

    builder
        .rule(fragments.string_body)
        .rhs([
            Symbol::N(fragments.string_body),
            Symbol::N(fragments.string_piece),
        ])
        .alt([]);

    builder
        .rule(fragments.string_literal)
        .rhs([
            t(PklTok::StringStart),
            Symbol::N(fragments.string_body),
            t(PklTok::StringEnd),
        ])
        .alt([
            t(PklTok::StringMultiStart),
            Symbol::N(fragments.string_body),
            t(PklTok::StringEnd),
        ]);
}

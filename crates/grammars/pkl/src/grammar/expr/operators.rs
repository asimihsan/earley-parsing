// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Operator ladder grammar fragments.

use crate::grammar::PklGrammarBuilderError;
use crate::grammar::expr::ExprFragments;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::{GrammarBuilder, NonTerm};

/// Define operator ladder productions for the expression grammar.
pub fn define_operators(
    builder: &mut GrammarBuilder<PklParseTok>,
    fragments: &ExprFragments,
    type_: NonTerm,
) -> Result<(), PklGrammarBuilderError> {
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder
        .expr_ladder(fragments.expr_cmp, fragments.atom)
        .postfix_chain(Symbol::N(fragments.postfix_suffix))
        // Unary minus binds tighter than exponentiation in upstream Pkl.
        .prefix_unary([
            PklParseTok::Base(PklTok::Not),
            PklParseTok::MinusBinaryEligible,
            PklParseTok::MinusUnaryOnly,
        ])
        .infix_right([PklParseTok::Base(PklTok::Pow)])
        .infix_left([
            PklParseTok::Base(PklTok::Star),
            PklParseTok::Base(PklTok::Div),
            PklParseTok::Base(PklTok::IntDiv),
            PklParseTok::Base(PklTok::Mod),
        ])
        .infix_left([
            PklParseTok::Base(PklTok::Plus),
            PklParseTok::MinusBinaryEligible,
        ])
        .infix_left([
            PklParseTok::Base(PklTok::Lt),
            PklParseTok::Base(PklTok::Lte),
            PklParseTok::Base(PklTok::Gt),
            PklParseTok::Base(PklTok::Gte),
        ])
        .emit()?;

    // `is` / `as` layer (RHS is a type).
    builder
        .rule(fragments.expr_is_as)
        .rhs([
            Symbol::N(fragments.expr_is_as),
            t(PklTok::Is),
            Symbol::N(type_),
        ])
        .alt([
            Symbol::N(fragments.expr_is_as),
            t(PklTok::As),
            Symbol::N(type_),
        ])
        .alt([Symbol::N(fragments.expr_cmp)]);

    builder
        .expr_ladder(fragments.expr, fragments.expr_is_as)
        .infix_left([
            PklParseTok::Base(PklTok::Equal),
            PklParseTok::Base(PklTok::NotEqual),
        ])
        .infix_left([PklParseTok::Base(PklTok::And)])
        .infix_left([PklParseTok::Base(PklTok::Or)])
        .infix_left([PklParseTok::Base(PklTok::Pipe)])
        .infix_right([PklParseTok::Base(PklTok::Coalesce)])
        .emit()?;

    Ok(())
}

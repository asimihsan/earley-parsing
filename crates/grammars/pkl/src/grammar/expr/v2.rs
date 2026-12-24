// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::grammar::PklGrammarBuilderError;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::GrammarBuilder;
use earley_parsing_core::grammar::{Grammar, Symbol};

/// Build a minimal Pkl expression grammar that enforces same-line postfix rules.
///
/// This grammar extends `expr v1` with postfix:
/// - call: `expr(…)` requires `(` on the same line as the callee
/// - subscript: `expr[…]` requires `[` on the same line as the base expr
///
/// Same-line constraints are enforced by parsing over [`PklParseTok`] instead
/// of [`PklTok`], using token-kind splitting.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This indicates a
/// bug in the grammar definition.
pub fn pkl_grammar_expr_v2() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("ExprFile")?;
    let file = builder.start();

    let expr = builder.nt("Expr")?;
    let add = builder.nt("ExprAdd")?;
    let mul = builder.nt("ExprMul")?;
    let postfix = builder.nt("ExprPostfix")?;
    let atom = builder.nt("ExprAtom")?;

    let lparen_any = builder.nt("LParenAny")?;
    let call_args_opt = builder.nt("CallArgsOpt")?;
    let call_suffix = builder.nt("CallSuffix")?;
    let subscript_suffix = builder.nt("SubscriptSuffix")?;

    let t = |tok| Symbol::T(PklParseTok::Base(tok));
    let p = |tok| Symbol::T(tok);

    builder.rule(file).rhs([Symbol::N(expr), t(PklTok::Eof)]);
    builder.rule(expr).rhs([Symbol::N(add)]);

    builder
        .rule(add)
        .rhs([Symbol::N(add), t(PklTok::Plus), Symbol::N(mul)])
        .alt([Symbol::N(add), t(PklTok::Minus), Symbol::N(mul)])
        .alt([Symbol::N(mul)]);

    builder
        .rule(mul)
        .rhs([Symbol::N(mul), t(PklTok::Star), Symbol::N(postfix)])
        .alt([Symbol::N(mul), t(PklTok::Div), Symbol::N(postfix)])
        .alt([Symbol::N(postfix)]);

    builder
        .rule(postfix)
        .rhs([Symbol::N(postfix), Symbol::N(call_suffix)])
        .alt([Symbol::N(postfix), Symbol::N(subscript_suffix)])
        .alt([Symbol::N(atom)]);

    builder.rule(call_suffix).rhs([
        p(PklParseTok::LParenSameLine),
        Symbol::N(call_args_opt),
        t(PklTok::RParen),
    ]);

    builder.rule(call_args_opt).rhs([Symbol::N(expr)]).alt([]);

    builder.rule(subscript_suffix).rhs([
        p(PklParseTok::LBrackSameLine),
        Symbol::N(expr),
        t(PklTok::RBrack),
    ]);

    builder
        .rule(atom)
        .rhs([t(PklTok::Int)])
        .alt([t(PklTok::Hex)])
        .alt([t(PklTok::Bin)])
        .alt([t(PklTok::Oct)])
        .alt([t(PklTok::Identifier)])
        .alt([Symbol::N(lparen_any), Symbol::N(add), t(PklTok::RParen)]);

    builder
        .rule(lparen_any)
        .rhs([p(PklParseTok::LParenSameLine)])
        .alt([p(PklParseTok::LParenAfterBreak)]);

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    Ok(grammar)
}

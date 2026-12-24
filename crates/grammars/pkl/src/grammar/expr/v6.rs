// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::grammar::PklGrammarBuilderError;
use crate::{PklParseTok, PklTok};
use earley_parsing_core::grammar::{Grammar, Symbol};
use earley_parsing_core::{GrammarBuilder, NonTerm};

#[allow(clippy::too_many_lines)]
fn define_expr_v6(
    builder: &mut GrammarBuilder<PklParseTok>,
) -> Result<NonTerm, PklGrammarBuilderError> {
    let expr = builder.nt("Expr")?;
    let coalesce = builder.nt("ExprCoalesce")?;
    let or = builder.nt("ExprOr")?;
    let and = builder.nt("ExprAnd")?;
    let eq = builder.nt("ExprEq")?;
    let cmp = builder.nt("ExprCmp")?;
    let add = builder.nt("ExprAdd")?;
    let mul = builder.nt("ExprMul")?;
    let pow = builder.nt("ExprPow")?;
    let unary = builder.nt("ExprUnary")?;
    let postfix = builder.nt("ExprPostfix")?;
    let atom = builder.nt("ExprAtom")?;

    let lparen_any = builder.nt("LParenAny")?;
    let call_args_opt = builder.nt("CallArgsOpt")?;
    let call_suffix = builder.nt("CallSuffix")?;
    let subscript_suffix = builder.nt("SubscriptSuffix")?;
    let member_suffix = builder.nt("MemberSuffix")?;
    let non_null_suffix = builder.nt("NonNullSuffix")?;

    let t = |tok| Symbol::T(PklParseTok::Base(tok));
    let p = |tok| Symbol::T(tok);

    builder.rule(expr).rhs([Symbol::N(coalesce)]);

    builder
        .rule(coalesce)
        .rhs([Symbol::N(or), t(PklTok::Coalesce), Symbol::N(coalesce)])
        .alt([Symbol::N(or)]);

    builder
        .rule(or)
        .rhs([Symbol::N(or), t(PklTok::Or), Symbol::N(and)])
        .alt([Symbol::N(and)]);

    builder
        .rule(and)
        .rhs([Symbol::N(and), t(PklTok::And), Symbol::N(eq)])
        .alt([Symbol::N(eq)]);

    builder
        .rule(eq)
        .rhs([Symbol::N(eq), t(PklTok::Equal), Symbol::N(cmp)])
        .alt([Symbol::N(eq), t(PklTok::NotEqual), Symbol::N(cmp)])
        .alt([Symbol::N(cmp)]);

    builder
        .rule(cmp)
        .rhs([Symbol::N(cmp), t(PklTok::Lt), Symbol::N(add)])
        .alt([Symbol::N(cmp), t(PklTok::Lte), Symbol::N(add)])
        .alt([Symbol::N(cmp), t(PklTok::Gt), Symbol::N(add)])
        .alt([Symbol::N(cmp), t(PklTok::Gte), Symbol::N(add)])
        .alt([Symbol::N(add)]);

    builder
        .rule(add)
        .rhs([Symbol::N(add), t(PklTok::Plus), Symbol::N(mul)])
        .alt([
            Symbol::N(add),
            p(PklParseTok::MinusBinaryEligible),
            Symbol::N(mul),
        ])
        .alt([Symbol::N(mul)]);

    builder
        .rule(mul)
        .rhs([Symbol::N(mul), t(PklTok::Star), Symbol::N(pow)])
        .alt([Symbol::N(mul), t(PklTok::Div), Symbol::N(pow)])
        .alt([Symbol::N(pow)]);

    builder
        .rule(pow)
        .rhs([Symbol::N(unary), t(PklTok::Pow), Symbol::N(pow)])
        .alt([Symbol::N(unary)]);

    builder
        .rule(unary)
        .rhs([t(PklTok::Not), Symbol::N(unary)])
        .alt([p(PklParseTok::MinusBinaryEligible), Symbol::N(unary)])
        .alt([p(PklParseTok::MinusUnaryOnly), Symbol::N(unary)])
        .alt([Symbol::N(postfix)]);

    builder
        .rule(postfix)
        .rhs([Symbol::N(postfix), Symbol::N(call_suffix)])
        .alt([Symbol::N(postfix), Symbol::N(subscript_suffix)])
        .alt([Symbol::N(postfix), Symbol::N(member_suffix)])
        .alt([Symbol::N(postfix), Symbol::N(non_null_suffix)])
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
        .rule(member_suffix)
        .rhs([t(PklTok::Dot), t(PklTok::Identifier)])
        .alt([t(PklTok::QDot), t(PklTok::Identifier)]);

    builder.rule(non_null_suffix).rhs([t(PklTok::NonNull)]);

    builder
        .rule(atom)
        .rhs([t(PklTok::Int)])
        .alt([t(PklTok::Hex)])
        .alt([t(PklTok::Bin)])
        .alt([t(PklTok::Oct)])
        .alt([t(PklTok::Float)])
        .alt([t(PklTok::Identifier)])
        .alt([Symbol::N(lparen_any), Symbol::N(add), t(PklTok::RParen)]);

    builder
        .rule(lparen_any)
        .rhs([p(PklParseTok::LParenSameLine)])
        .alt([p(PklParseTok::LParenAfterBreak)]);

    Ok(expr)
}

/// Build a minimal Pkl expression grammar with boolean + comparison operators.
///
/// This grammar extends expr v5 with:
/// - comparisons: `<`, `<=`, `>`, `>=`
/// - equality: `==`, `!=`
/// - boolean: `&&`, `||`
///
/// Precedence matches upstream `Operator` ordering:
/// - `||` lower than `&&`
/// - `&&` lower than `==`/`!=`
/// - `==`/`!=` lower than `<`/`<=`/`>`/`>=`
/// - all of the above still higher precedence than `??`
///
/// All of these infix operators are left-associative in upstream and are
/// encoded as such here.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This indicates a
/// bug in the grammar definition.
pub fn pkl_grammar_expr_v6() -> Result<Grammar<PklParseTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("ExprFile")?;
    let file = builder.start();

    let expr = define_expr_v6(&mut builder)?;
    let t = |tok| Symbol::T(PklParseTok::Base(tok));

    builder.rule(file).rhs([Symbol::N(expr), t(PklTok::Eof)]);

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    Ok(grammar)
}

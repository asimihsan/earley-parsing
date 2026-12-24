// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::PklTok;
use crate::grammar::PklGrammarBuilderError;
use earley_parsing_core::grammar::{Grammar, Symbol};
use earley_parsing_core::{GrammarBuilder, NonTerm};

/// Build a minimal Pkl expression grammar for early operator fixtures.
///
/// This grammar is intentionally small and encodes precedence/associativity:
/// - parentheses,
/// - integer literals,
/// - `*`/`/` tighter than `+`/`-`,
/// - left associativity for these operators.
///
/// It is designed to accept `tests/fixtures/expr_ops.pkl` when paired with a
/// deterministic lexer and a token-stream parser.
///
/// # Errors
/// Returns an error if the grammar could not be constructed. This indicates a
/// bug in the grammar definition.
pub fn pkl_grammar_expr_v1() -> Result<Grammar<PklTok>, PklGrammarBuilderError> {
    let mut builder = GrammarBuilder::new("ExprFile")?;
    let file = builder.start();

    let expr = builder.nt("Expr")?;
    let add = builder.nt("ExprAdd")?;
    let mul = builder.nt("ExprMul")?;
    let atom = builder.nt("ExprAtom")?;

    let t = |tok| Symbol::T(tok);

    builder.rule(file).rhs([Symbol::N(expr), t(PklTok::Eof)]);
    builder.rule(expr).rhs([Symbol::N(add)]);

    builder
        .rule(add)
        .rhs([Symbol::N(add), t(PklTok::Plus), Symbol::N(mul)])
        .alt([Symbol::N(add), t(PklTok::Minus), Symbol::N(mul)])
        .alt([Symbol::N(mul)]);

    builder
        .rule(mul)
        .rhs([Symbol::N(mul), t(PklTok::Star), Symbol::N(atom)])
        .alt([Symbol::N(mul), t(PklTok::Div), Symbol::N(atom)])
        .alt([Symbol::N(atom)]);

    builder.rule(atom).rhs([t(PklTok::Int)]).alt([
        t(PklTok::LParen),
        Symbol::N(add),
        t(PklTok::RParen),
    ]);

    let grammar = builder.build()?;
    debug_assert_eq!(grammar.start, file);
    validate_expr_v1_grammar(&grammar, file, expr, add, mul, atom);
    Ok(grammar)
}

#[allow(clippy::missing_panics_doc)]
fn validate_expr_v1_grammar(
    grammar: &Grammar<PklTok>,
    file: NonTerm,
    expr: NonTerm,
    add: NonTerm,
    mul: NonTerm,
    atom: NonTerm,
) {
    debug_assert_eq!(grammar.pretty_nt(file), "ExprFile");
    debug_assert_eq!(grammar.pretty_nt(expr), "Expr");
    debug_assert_eq!(grammar.pretty_nt(add), "ExprAdd");
    debug_assert_eq!(grammar.pretty_nt(mul), "ExprMul");
    debug_assert_eq!(grammar.pretty_nt(atom), "ExprAtom");
}

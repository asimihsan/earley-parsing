// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{BinOpParts, ExprLadderParts, GrammarBuilder};
use crate::ParseOptions;
use crate::Parser;
use crate::Span;
use crate::cst::{CstNode, CstOptions};
use crate::grammar::Symbol;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Num,
    Plus,
    Minus,
    Star,
    Caret,
    Bang,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn contains_nonterminal(node: &CstNode<Tok>, needle: crate::grammar::NonTerm) -> bool {
    match node {
        CstNode::NonTerminal {
            symbol, children, ..
        } => *symbol == needle || children.iter().any(|c| contains_nonterminal(c, needle)),
        CstNode::Hidden { children, .. } => {
            children.iter().any(|c| contains_nonterminal(c, needle))
        }
        _ => false,
    }
}

fn hidden_node_count(node: &CstNode<Tok>) -> usize {
    match node {
        CstNode::Hidden { children, .. } => {
            1 + children.iter().map(hidden_node_count).sum::<usize>()
        }
        CstNode::NonTerminal { children, .. } => children.iter().map(hidden_node_count).sum(),
        _ => 0,
    }
}

#[test]
fn precedence_ladder_groups_mul_under_add() {
    let mut builder = GrammarBuilder::<Tok>::new("Add").unwrap();
    let add = builder.start();
    let mul = builder.nt("Mul").unwrap();
    let prefix = builder.nt("Prefix").unwrap();
    let pow = builder.nt("Pow").unwrap();
    let atom = builder.nt("Atom").unwrap();

    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);
    builder.binop_right_assoc(pow, atom, [Tok::Caret]);
    builder.prefix_unary(prefix, pow, [Tok::Bang]);
    builder.binop_left_assoc(mul, prefix, [Tok::Star]);
    builder.binop_left_assoc(add, mul, [Tok::Plus, Tok::Minus]);

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Num, Tok::Plus, Tok::Num, Tok::Star, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        symbol, children, ..
    } = cst
    else {
        panic!("expected non-terminal root");
    };
    assert_eq!(symbol, add);

    let mul_child = children.iter().find_map(|child| match child {
        CstNode::NonTerminal {
            symbol, input_span, ..
        } if *symbol == mul => Some(*input_span),
        _ => None,
    });
    assert_eq!(
        mul_child,
        Some(Span::new(2, 5)),
        "expected right operand to be Mul over `2*3`"
    );
}

#[test]
fn left_associative_grouping_is_left_nested() {
    let mut builder = GrammarBuilder::<Tok>::new("Add").unwrap();
    let add = builder.start();
    let mul = builder.nt("Mul").unwrap();
    let atom = builder.nt("Atom").unwrap();

    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);
    builder.binop_left_assoc(mul, atom, [Tok::Star]);
    builder.binop_left_assoc(add, mul, [Tok::Minus]);

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Num, Tok::Minus, Tok::Num, Tok::Minus, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        symbol, children, ..
    } = cst
    else {
        panic!("expected non-terminal root");
    };
    assert_eq!(symbol, add);
    assert_eq!(children.len(), 3, "expected `Add -> Add Op Mul` shape");

    let CstNode::NonTerminal {
        symbol: left_symbol,
        input_span: left_span,
        ..
    } = &children[0]
    else {
        panic!("expected left child to be Add");
    };
    assert_eq!(*left_symbol, add);
    assert_eq!(*left_span, Span::new(0, 3), "expected `(1-2)` span");

    let CstNode::NonTerminal {
        symbol: right_symbol,
        input_span: right_span,
        ..
    } = &children[2]
    else {
        panic!("expected right child to be Mul");
    };
    assert_eq!(*right_symbol, mul);
    assert_eq!(*right_span, Span::new(4, 5), "expected trailing `3` span");
}

#[test]
fn right_associative_grouping_is_right_nested() {
    let mut builder = GrammarBuilder::<Tok>::new("Pow").unwrap();
    let pow = builder.start();
    let atom = builder.nt("Atom").unwrap();
    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);
    builder.binop_right_assoc(pow, atom, [Tok::Caret]);

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Num, Tok::Caret, Tok::Num, Tok::Caret, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        symbol, children, ..
    } = cst
    else {
        panic!("expected non-terminal root");
    };
    assert_eq!(symbol, pow);
    assert_eq!(children.len(), 3, "expected `Pow -> Atom Op Pow` shape");

    let CstNode::NonTerminal {
        symbol: right_symbol,
        input_span: right_span,
        ..
    } = &children[2]
    else {
        panic!("expected right child to be Pow");
    };
    assert_eq!(*right_symbol, pow);
    assert_eq!(*right_span, Span::new(2, 5), "expected `2^3` span");
}

#[test]
fn cst_hides_expr_helper_nonterminals_by_default() {
    let mut builder = GrammarBuilder::<Tok>::new("Add").unwrap();
    let add = builder.start();
    let atom = builder.nt("Atom").unwrap();
    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);

    let parts: BinOpParts = builder.binop_left_assoc_parts(add, atom, [Tok::Plus]);

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Num, Tok::Plus, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let hidden = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst hidden");
    assert!(
        !contains_nonterminal(&hidden, parts.op),
        "internal Op symbol should be hidden when include_internal=false"
    );
    assert!(
        hidden_node_count(&hidden) > 0,
        "expected Hidden markers when internal nodes are hidden"
    );

    let included = result
        .cst(
            parser.grammar(),
            &tokens,
            CstOptions {
                include_epsilons: true,
                include_internal: true,
            },
        )
        .expect("cst include internal");
    assert!(
        contains_nonterminal(&included, parts.op),
        "expected internal Op symbol to appear when include_internal=true"
    );
    assert_eq!(
        hidden_node_count(&included),
        0,
        "Hidden markers should not appear when internal nodes are included"
    );
}

#[test]
fn expr_ladder_groups_mul_under_add() {
    let mut builder = GrammarBuilder::<Tok>::new("Expr").unwrap();
    let expr = builder.start();
    let atom = builder.nt("Atom").unwrap();

    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);

    builder
        .expr_ladder(expr, atom)
        .infix_left_named("Mul", [Tok::Star])
        .infix_left([Tok::Plus])
        .emit()
        .expect("emit");

    let mul = builder.nt("Mul").unwrap();

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Num, Tok::Plus, Tok::Num, Tok::Star, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        symbol, children, ..
    } = cst
    else {
        panic!("expected non-terminal root");
    };
    assert_eq!(symbol, expr);

    let mul_child = children.iter().find_map(|child| match child {
        CstNode::NonTerminal {
            symbol, input_span, ..
        } if *symbol == mul => Some(*input_span),
        _ => None,
    });
    assert_eq!(
        mul_child,
        Some(Span::new(2, 5)),
        "expected right operand to be Mul over `2*3`"
    );
}

#[test]
fn expr_ladder_right_assoc_groups_right_nested() {
    let mut builder = GrammarBuilder::<Tok>::new("Pow").unwrap();
    let pow = builder.start();
    let atom = builder.nt("Atom").unwrap();
    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);

    builder
        .expr_ladder(pow, atom)
        .infix_right([Tok::Caret])
        .emit()
        .expect("emit");

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Num, Tok::Caret, Tok::Num, Tok::Caret, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let cst = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst");

    let CstNode::NonTerminal {
        symbol, children, ..
    } = cst
    else {
        panic!("expected non-terminal root");
    };
    assert_eq!(symbol, pow);
    assert_eq!(children.len(), 3, "expected `Pow -> Atom Op Pow` shape");

    let CstNode::NonTerminal {
        symbol: right_symbol,
        input_span: right_span,
        ..
    } = &children[2]
    else {
        panic!("expected right child to be Pow");
    };
    assert_eq!(*right_symbol, pow);
    assert_eq!(*right_span, Span::new(2, 5), "expected `2^3` span");
}

#[test]
fn expr_ladder_hides_internal_layers_by_default() {
    let mut builder = GrammarBuilder::<Tok>::new("Expr").unwrap();
    let expr = builder.start();
    let atom = builder.nt("Atom").unwrap();
    builder.rule(atom).rhs([Symbol::T(Tok::Num)]);

    // Build a 2-layer ladder where the intermediate layer is unnamed (internal).
    let parts: ExprLadderParts = builder
        .expr_ladder(expr, atom)
        .infix_left([Tok::Star])
        .infix_left([Tok::Plus])
        .emit()
        .expect("emit");
    assert!(
        !parts.internal.is_empty(),
        "expected internal helper nonterminals"
    );

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    // Exercise both operator layers so their helper symbols appear in the CST.
    let tokens = [Tok::Num, Tok::Plus, Tok::Num, Tok::Star, Tok::Num];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let hidden = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst hidden");
    for nt in &parts.internal {
        assert!(
            !contains_nonterminal(&hidden, *nt),
            "expected internal nonterminal {nt:?} to be hidden by default"
        );
    }

    let included = result
        .cst(
            parser.grammar(),
            &tokens,
            CstOptions {
                include_epsilons: true,
                include_internal: true,
            },
        )
        .expect("cst include internal");
    assert!(
        parts
            .internal
            .iter()
            .any(|nt| contains_nonterminal(&included, *nt)),
        "expected at least one internal nonterminal to appear when include_internal=true"
    );
}

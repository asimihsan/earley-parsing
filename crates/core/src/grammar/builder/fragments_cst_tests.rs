// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::GrammarBuilder;
use crate::ParseOptions;
use crate::Parser;
use crate::cst::{CstNode, CstOptions};
use crate::grammar::NonTerm;
use crate::grammar::Symbol;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    Item,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn contains_nonterminal(node: &CstNode<Tok>, needle: NonTerm) -> bool {
    match node {
        CstNode::NonTerminal {
            symbol, children, ..
        } => *symbol == needle || children.iter().any(|c| contains_nonterminal(c, needle)),
        CstNode::Hidden { children, .. } => {
            children.iter().any(|c| contains_nonterminal(c, needle))
        }
        CstNode::Terminal { .. } | CstNode::Epsilon { .. } => false,
    }
}

fn hidden_node_count(node: &CstNode<Tok>) -> usize {
    match node {
        CstNode::Hidden { children, .. } => {
            1 + children.iter().map(hidden_node_count).sum::<usize>()
        }
        CstNode::NonTerminal { children, .. } => children.iter().map(hidden_node_count).sum(),
        CstNode::Terminal { .. } | CstNode::Epsilon { .. } => 0,
    }
}

#[test]
fn cst_hides_user_allocated_internal_nonterminals_by_default() {
    let mut builder = GrammarBuilder::<Tok>::new("S").unwrap();
    let s = builder.start();
    let inner = builder.internal_nt("inner");
    builder.rule(s).rhs([Symbol::N(inner)]);
    builder.rule(inner).rhs([Symbol::T(Tok::Item)]);

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::Item];
    let result = parser.parse(&tokens, ParseOptions::builder().return_forest(true).build());
    assert!(result.accepted);

    let hidden = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst hidden");
    assert!(
        !contains_nonterminal(&hidden, inner),
        "internal symbol should be hidden when include_internal=false"
    );
    assert!(
        hidden_node_count(&hidden) > 0,
        "expected at least one Hidden marker when internal nodes are hidden"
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
        contains_nonterminal(&included, inner),
        "expected internal symbol to appear when include_internal=true"
    );
    assert_eq!(
        hidden_node_count(&included),
        0,
        "Hidden markers should not appear when internal nodes are included"
    );
}

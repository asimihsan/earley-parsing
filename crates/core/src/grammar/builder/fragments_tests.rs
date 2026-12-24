// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::{DelimitedSepBy0Parts, GrammarBuilder, TerminatorMode};
use crate::ParseOptions;
use crate::Parser;
use crate::cst::{CstNode, CstOptions};
use crate::grammar::Symbol;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tok {
    LParen,
    RParen,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Semi,
    Newline,
    Key,
    Value,
    Item,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

fn rhs_lists(
    grammar: &crate::grammar::Grammar<Tok>,
    lhs: crate::grammar::NonTerm,
) -> Vec<Vec<Symbol<Tok>>> {
    grammar
        .prod_ids_of(lhs)
        .unwrap_or_default()
        .iter()
        .map(|&idx| grammar.productions[idx].rhs.clone())
        .collect()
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
fn delimited_sep_by0_parts_emits_expected_productions() {
    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    let parts: DelimitedSepBy0Parts = builder
        .delimited_sep_by0_parts(list)
        .open(&Tok::LParen)
        .item(&Tok::Item)
        .sep(&Tok::Comma)
        .close(&Tok::RParen)
        .parts();
    let grammar = builder.build().unwrap();

    assert_eq!(
        rhs_lists(&grammar, list),
        vec![vec![
            Symbol::T(Tok::LParen),
            Symbol::N(parts.items),
            Symbol::T(Tok::RParen)
        ]]
    );
    assert_eq!(
        rhs_lists(&grammar, parts.items),
        vec![vec![], vec![Symbol::N(parts.nonempty)]]
    );
}

#[test]
fn delimited_sep_by0_rejects_leading_separator() {
    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    builder
        .delimited_sep_by0(list)
        .open(&Tok::LParen)
        .item(&Tok::Item)
        .sep(&Tok::Comma)
        .close(&Tok::RParen)
        .emit();
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let accepts = |tokens: &[Tok]| parser.parse(tokens, ParseOptions::default()).accepted;
    assert!(accepts(&[Tok::LParen, Tok::RParen]));
    assert!(accepts(&[Tok::LParen, Tok::Item, Tok::RParen]));
    assert!(accepts(&[
        Tok::LParen,
        Tok::Item,
        Tok::Comma,
        Tok::Item,
        Tok::RParen
    ]));
    assert!(!accepts(&[Tok::LParen, Tok::Comma, Tok::Item, Tok::RParen]));
    assert!(!accepts(&[Tok::LParen, Tok::Item, Tok::Comma, Tok::RParen]));
}

#[test]
fn delimited_sep_by0_trailing_accepts_trailing_and_rejects_double_separator() {
    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    builder
        .delimited_sep_by0_trailing(list)
        .open(&Tok::LParen)
        .item(&Tok::Item)
        .sep(&Tok::Comma)
        .close(&Tok::RParen)
        .emit();
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let accepts = |tokens: &[Tok]| parser.parse(tokens, ParseOptions::default()).accepted;
    assert!(accepts(&[Tok::LParen, Tok::RParen]));
    assert!(accepts(&[Tok::LParen, Tok::Item, Tok::RParen]));
    assert!(accepts(&[Tok::LParen, Tok::Item, Tok::Comma, Tok::RParen]));
    assert!(accepts(&[
        Tok::LParen,
        Tok::Item,
        Tok::Comma,
        Tok::Item,
        Tok::RParen
    ]));
    assert!(accepts(&[
        Tok::LParen,
        Tok::Item,
        Tok::Comma,
        Tok::Item,
        Tok::Comma,
        Tok::RParen
    ]));

    // Leading separator.
    assert!(!accepts(&[Tok::LParen, Tok::Comma, Tok::Item, Tok::RParen]));

    // Double separator (missing item).
    assert!(!accepts(&[
        Tok::LParen,
        Tok::Item,
        Tok::Comma,
        Tok::Comma,
        Tok::Item,
        Tok::RParen
    ]));
    assert!(!accepts(&[
        Tok::LParen,
        Tok::Item,
        Tok::Comma,
        Tok::Comma,
        Tok::RParen
    ]));
}

#[test]
fn object_members_helper_accepts_members_and_rejects_leading_comma() {
    let mut builder = GrammarBuilder::<Tok>::new("Object").unwrap();
    let object = builder.start();
    let pair = builder.nt("Pair").unwrap();
    builder.rule(pair).rhs([
        Symbol::T(Tok::Key),
        Symbol::T(Tok::Colon),
        Symbol::T(Tok::Value),
    ]);

    builder
        .object_members_sep_by0(object)
        .lbrace(&Tok::LBrace)
        .pair(pair)
        .comma(&Tok::Comma)
        .rbrace(&Tok::RBrace)
        .emit();
    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let accepts = |tokens: &[Tok]| parser.parse(tokens, ParseOptions::default()).accepted;
    assert!(accepts(&[Tok::LBrace, Tok::RBrace]));
    assert!(accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::RBrace
    ]));
    assert!(accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::Comma,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::RBrace
    ]));
    assert!(!accepts(&[
        Tok::LBrace,
        Tok::Comma,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::RBrace
    ]));
}

#[test]
fn object_members_trailing_helper_accepts_trailing_and_rejects_double_comma() {
    let mut builder = GrammarBuilder::<Tok>::new("Object").unwrap();
    let object = builder.start();
    let pair = builder.nt("Pair").unwrap();
    builder.rule(pair).rhs([
        Symbol::T(Tok::Key),
        Symbol::T(Tok::Colon),
        Symbol::T(Tok::Value),
    ]);

    builder
        .object_members_sep_by0_trailing(object)
        .lbrace(&Tok::LBrace)
        .pair(pair)
        .comma(&Tok::Comma)
        .rbrace(&Tok::RBrace)
        .emit();

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let accepts = |tokens: &[Tok]| parser.parse(tokens, ParseOptions::default()).accepted;
    assert!(accepts(&[Tok::LBrace, Tok::RBrace]));
    assert!(accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::RBrace
    ]));
    assert!(accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::Comma,
        Tok::RBrace
    ]));
    assert!(accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::Comma,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::Comma,
        Tok::RBrace
    ]));

    // Leading comma.
    assert!(!accepts(&[
        Tok::LBrace,
        Tok::Comma,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::RBrace
    ]));

    // Double comma (missing member).
    assert!(!accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::Comma,
        Tok::Comma,
        Tok::RBrace
    ]));
}

#[test]
fn object_members_helper_accepts_inline_pair_fragment() {
    let mut builder = GrammarBuilder::<Tok>::new("Object").unwrap();
    let object = builder.start();

    builder
        .object_members_sep_by0(object)
        .lbrace(&Tok::LBrace)
        .pair([
            Symbol::T(Tok::Key),
            Symbol::T(Tok::Colon),
            Symbol::T(Tok::Value),
        ])
        .comma(&Tok::Comma)
        .rbrace(&Tok::RBrace)
        .emit();

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let accepts = |tokens: &[Tok]| parser.parse(tokens, ParseOptions::default()).accepted;
    assert!(accepts(&[
        Tok::LBrace,
        Tok::Key,
        Tok::Colon,
        Tok::Value,
        Tok::RBrace
    ]));
}

#[test]
fn statement_terminator_set_allows_newline_or_semicolon() {
    let mut builder = GrammarBuilder::<Tok>::new("Stmt").unwrap();
    let stmt = builder.start();

    builder
        .terminated_by_set_parts(stmt)
        .item(&Tok::Item)
        .terminators([Tok::Semi, Tok::Newline])
        .mode(TerminatorMode::Optional)
        .parts();

    let grammar = builder.build().unwrap();
    let parser = Parser::new(grammar);

    let accepts = |tokens: &[Tok]| parser.parse(tokens, ParseOptions::default()).accepted;
    assert!(accepts(&[Tok::Item]));
    assert!(accepts(&[Tok::Item, Tok::Semi]));
    assert!(accepts(&[Tok::Item, Tok::Newline]));
}

#[test]
fn cst_hides_internal_helper_nonterminals_by_default() {
    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    let parts = builder
        .delimited_sep_by0_parts(list)
        .open(&Tok::LParen)
        .item(&Tok::Item)
        .sep(&Tok::Comma)
        .close(&Tok::RParen)
        .parts();

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::LParen, Tok::Item, Tok::RParen];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let hidden = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst hidden");
    assert!(
        !contains_nonterminal(&hidden, parts.items),
        "internal Items symbol should be hidden when include_internal=false"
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
        contains_nonterminal(&included, parts.items),
        "expected internal Items symbol to appear when include_internal=true"
    );
    assert_eq!(
        hidden_node_count(&included),
        0,
        "Hidden markers should not appear when internal nodes are included"
    );
}

fn cst_hides_internal_helper_nonterminals_by_default_trailing() {
    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    let parts = builder
        .delimited_sep_by0_trailing_parts(list)
        .open(&Tok::LParen)
        .item(&Tok::Item)
        .sep(&Tok::Comma)
        .close(&Tok::RParen)
        .parts();

    let grammar = std::sync::Arc::new(builder.build().unwrap());
    let parser = Parser::new(grammar);

    let tokens = [Tok::LParen, Tok::Item, Tok::Comma, Tok::RParen];
    let result = parser.parse(&tokens, ParseOptions::default());
    assert!(result.accepted);

    let hidden = result
        .cst(parser.grammar(), &tokens, CstOptions::default())
        .expect("cst hidden");
    assert!(
        !contains_nonterminal(&hidden, parts.items),
        "internal Items symbol should be hidden when include_internal=false"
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
        contains_nonterminal(&included, parts.items),
        "expected internal Items symbol to appear when include_internal=true"
    );
    assert_eq!(
        hidden_node_count(&included),
        0,
        "Hidden markers should not appear when internal nodes are included"
    );
}

#[test]
fn bon_builder_helpers_preserve_track_caller_locations() {
    let mut builder = GrammarBuilder::<Tok>::new("List").unwrap();
    let list = builder.start();
    let _parts = builder
        .delimited_sep_by0_parts(list)
        .open(&Tok::LParen)
        .item(&Tok::Item)
        .sep(&Tok::Comma)
        .close(&Tok::RParen)
        .parts();
    let parts_line = line!() - 1;
    let at = builder.production_sites[0];
    assert_eq!(
        (at.file(), at.line()),
        (file!(), parts_line),
        "expected caller location to point at the builder call site"
    );
}

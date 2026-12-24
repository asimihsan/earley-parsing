// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::super::token_set::Token;
use super::stats::TokenOrigin;
use super::{CompiledLex, TextEarley, TextEarleyFlags, TextLimits};
use crate::grammar::Symbol;
use crate::local_lexing::{LexConfig, Lexed, Selector, SelectorMeta, TerminalLex};
use crate::test_util::Tok;
use crate::{GrammarBuilder, earley::item::Item};
use std::sync::Arc;

#[derive(Debug, Default)]
struct PanicLexer;

impl TerminalLex<Tok> for PanicLexer {
    fn lex_at(&mut self, _kind: &Tok, _input: &str, _start: usize, _out: &mut Vec<Lexed<Tok>>) {
        unreachable!("lexer should not be called by scheduling-invariant tests");
    }
}

#[derive(Debug, Default)]
struct PanicSelector;

impl Selector<Tok> for PanicSelector {
    fn select_at(
        &mut self,
        _start: usize,
        _meta: &SelectorMeta<Tok>,
        _candidates: &[Lexed<Tok>],
        _out: &mut Vec<Lexed<Tok>>,
    ) {
        unreachable!("selector should not be called by scheduling-invariant tests");
    }
}

fn simple_grammar() -> Arc<crate::grammar::Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    Arc::new(builder.build().unwrap())
}

#[test]
fn token_admitted_after_waiter_advances_immediately() {
    let grammar = simple_grammar();
    let lex = LexConfig::default();
    let compiled = CompiledLex::compile(&grammar, &lex).unwrap();
    let tid = *compiled.id_of_kind.get(&Tok::A).unwrap();

    let mut lexer = PanicLexer;
    let mut selector = PanicSelector;
    let limits = TextLimits::new(None, None, None);
    let flags = {
        let flags = TextEarleyFlags::new(false, false, false);
        #[cfg(feature = "events")]
        let flags = flags.with_capture_events(false);
        flags
    };
    let mut earley = TextEarley::new(
        grammar,
        "a",
        &mut lexer,
        &mut selector,
        compiled,
        limits,
        flags,
    );

    let pid = 0usize;
    let _ = earley.insert_item(0, Item::seed(pid, 0)).unwrap();

    let demanded = earley.closure(0).unwrap();
    assert!(demanded.contains(&tid));

    earley
        .admit_token(
            0,
            Token {
                terminal: tid,
                end_raw: 1,
            },
            TokenOrigin::Demanded,
        )
        .unwrap();

    assert!(earley.is_accepted(1));
    assert!(earley.active_positions.contains(&1));
}

#[test]
fn waiter_registered_after_token_catches_up_against_existing_tokens() {
    let grammar = simple_grammar();
    let lex = LexConfig::default();
    let compiled = CompiledLex::compile(&grammar, &lex).unwrap();
    let tid = *compiled.id_of_kind.get(&Tok::A).unwrap();

    let mut lexer = PanicLexer;
    let mut selector = PanicSelector;
    let limits = TextLimits::new(None, None, None);
    let flags = {
        let flags = TextEarleyFlags::new(false, false, false);
        #[cfg(feature = "events")]
        let flags = flags.with_capture_events(false);
        flags
    };
    let mut earley = TextEarley::new(
        grammar,
        "a",
        &mut lexer,
        &mut selector,
        compiled,
        limits,
        flags,
    );

    let pid = 0usize;
    let _ = earley.insert_item(0, Item::seed(pid, 0)).unwrap();

    earley
        .admit_token(
            0,
            Token {
                terminal: tid,
                end_raw: 1,
            },
            TokenOrigin::Demanded,
        )
        .unwrap();

    let demanded = earley.closure(0).unwrap();
    assert!(demanded.contains(&tid));

    assert!(earley.is_accepted(1));
    assert!(earley.active_positions.contains(&1));
}

#[test]
fn token_and_waiter_insertion_order_is_deterministic() {
    #[derive(Clone, Copy, Debug)]
    enum Order {
        WaiterThenToken,
        TokenThenWaiter,
    }

    fn run(order: Order) -> Vec<Item> {
        let grammar = simple_grammar();
        let lex = LexConfig::default();
        let compiled = CompiledLex::compile(&grammar, &lex).unwrap();
        let tid = *compiled.id_of_kind.get(&Tok::A).unwrap();

        let mut lexer = PanicLexer;
        let mut selector = PanicSelector;
        let limits = TextLimits::new(None, None, None);
        let flags = {
            let flags = TextEarleyFlags::new(false, false, false);
            #[cfg(feature = "events")]
            let flags = flags.with_capture_events(false);
            flags
        };
        let mut earley = TextEarley::new(
            grammar,
            "a",
            &mut lexer,
            &mut selector,
            compiled,
            limits,
            flags,
        );

        let pid = 0usize;
        let _ = earley.insert_item(0, Item::seed(pid, 0)).unwrap();

        let tok = Token {
            terminal: tid,
            end_raw: 1,
        };

        match order {
            Order::WaiterThenToken => {
                let _ = earley.closure(0).unwrap();
                earley.admit_token(0, tok, TokenOrigin::Demanded).unwrap();
            }
            Order::TokenThenWaiter => {
                earley.admit_token(0, tok, TokenOrigin::Demanded).unwrap();
                let _ = earley.closure(0).unwrap();
            }
        }

        assert!(earley.is_accepted(1));

        let mut items: Vec<Item> = earley
            .columns
            .get(&1)
            .map_or(Vec::new(), |state| state.col.iter().copied().collect());
        items.sort_by_key(|item| (item.prod, item.dot, item.origin));
        items
    }

    assert_eq!(
        run(Order::WaiterThenToken),
        run(Order::TokenThenWaiter),
        "token/waiter scheduling order must not change results"
    );
}

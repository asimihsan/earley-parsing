// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Use the reference JSON grammar with bounded text sessions.

#![allow(clippy::expect_used)]

use earley_parsing_core::grammar::Symbol;
use earley_parsing_core::parser::resumable::{
    NonterminalId, PreparedGrammar, PreparedTerminal, RawProduction, RawSymbol, TerminalId,
    TerminalKey,
};
use earley_parsing_grammars::json::{JsonTok, grammar_builder};

const TERMINALS: [JsonTok; 11] = [
    JsonTok::LBrace,
    JsonTok::RBrace,
    JsonTok::LBracket,
    JsonTok::RBracket,
    JsonTok::Comma,
    JsonTok::Colon,
    JsonTok::String,
    JsonTok::Number,
    JsonTok::True,
    JsonTok::False,
    JsonTok::Null,
];

pub const fn terminal_id(token: JsonTok) -> TerminalId {
    TerminalId(match token {
        JsonTok::LBrace => 0,
        JsonTok::RBrace => 1,
        JsonTok::LBracket => 2,
        JsonTok::RBracket => 3,
        JsonTok::Comma => 4,
        JsonTok::Colon => 5,
        JsonTok::String => 6,
        JsonTok::Number => 7,
        JsonTok::True => 8,
        JsonTok::False => 9,
        JsonTok::Null => 10,
        JsonTok::Whitespace | JsonTok::Invalid => u32::MAX,
    })
}

const fn terminal_key(token: JsonTok) -> &'static [u8] {
    match token {
        JsonTok::LBrace => b"lbrace",
        JsonTok::RBrace => b"rbrace",
        JsonTok::LBracket => b"lbracket",
        JsonTok::RBracket => b"rbracket",
        JsonTok::Comma => b"comma",
        JsonTok::Colon => b"colon",
        JsonTok::String => b"string",
        JsonTok::Number => b"number",
        JsonTok::True => b"true",
        JsonTok::False => b"false",
        JsonTok::Null => b"null",
        JsonTok::Whitespace | JsonTok::Invalid => b"unsupported",
    }
}

pub fn prepared_json() -> PreparedGrammar<JsonTok> {
    let grammar = grammar_builder().expect("JSON grammar");
    let terminals = TERMINALS
        .iter()
        .map(|token| PreparedTerminal::normal(TerminalKey::new(Box::from(terminal_key(*token)))))
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let productions = grammar
        .productions
        .iter()
        .map(|production| RawProduction {
            lhs: NonterminalId(
                usize::from(production.lhs)
                    .try_into()
                    .expect("nonterminal fits u32"),
            ),
            rhs: production
                .rhs
                .iter()
                .map(|symbol| match symbol {
                    Symbol::N(nonterminal) => RawSymbol::Nonterminal(NonterminalId(
                        usize::from(*nonterminal)
                            .try_into()
                            .expect("nonterminal fits u32"),
                    )),
                    Symbol::T(token) => {
                        let id = terminal_id(*token);
                        assert_ne!(id.0, u32::MAX, "grammar token must have a stable ID");
                        RawSymbol::Terminal(id)
                    }
                })
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        })
        .collect::<Vec<_>>()
        .into_boxed_slice();
    PreparedGrammar::new(
        NonterminalId(
            usize::from(grammar.start)
                .try_into()
                .expect("start fits u32"),
        ),
        terminals,
        productions,
        Box::new([]),
        Box::from(&b"json-reference-v1"[..]),
    )
}

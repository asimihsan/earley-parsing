// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Test fixtures for shared grammars and token sequences.

#![allow(dead_code)] // Fixtures are used across the test suite
#![allow(clippy::missing_panics_doc)]
#![allow(clippy::unwrap_used)]

use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use std::sync::Arc;

// -----------------------------------------------------------------------------
// Grammars
// -----------------------------------------------------------------------------

/// `S → A`
#[must_use]
pub fn simple_s_to_a() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A)]);
    Arc::new(builder.build().unwrap())
}

/// `S → A B`
#[must_use]
pub fn sequence_a_b() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([Symbol::T(Tok::A), Symbol::T(Tok::B)]);
    Arc::new(builder.build().unwrap())
}

/// `S → A, A → a`
#[must_use]
pub fn s_to_nt_a() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    let a = builder.nt("A").unwrap();
    builder.rule(s).rhs([Symbol::N(a)]);
    builder.rule(a).rhs([Symbol::T(Tok::A)]);
    Arc::new(builder.build().unwrap())
}

/// `S → ε`
#[must_use]
pub fn s_to_epsilon() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder.rule(s).rhs([]);
    Arc::new(builder.build().unwrap())
}

/// `S → 'A' | 'B'`
#[must_use]
pub fn s_to_a_or_b() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::A)])
        .alt([Symbol::T(Tok::B)]);
    Arc::new(builder.build().unwrap())
}

/// `S → S 'A' | 'A'` (left-recursive)
#[must_use]
pub fn left_recursive_n_as() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::N(s), Symbol::T(Tok::A)])
        .alt([Symbol::T(Tok::A)]);
    Arc::new(builder.build().unwrap())
}

/// `S → '(' S ')' | ε`
#[must_use]
pub fn simple_parentheses() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LParen), Symbol::N(s), Symbol::T(Tok::RParen)])
        .alt([]);
    Arc::new(builder.build().unwrap())
}

/// `E → E + T | T, T → T * F | F, F → (E) | id`
#[must_use]
pub fn arithmetic_expr() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("E").unwrap();
    let e = builder.start();
    let t = builder.nt("T").unwrap();
    let f = builder.nt("F").unwrap();

    builder
        .rule(e)
        .rhs([Symbol::N(e), Symbol::T(Tok::Plus), Symbol::N(t)])
        .alt([Symbol::N(t)]);

    builder
        .rule(t)
        .rhs([Symbol::N(t), Symbol::T(Tok::Star), Symbol::N(f)])
        .alt([Symbol::N(f)]);

    builder
        .rule(f)
        .rhs([Symbol::T(Tok::LParen), Symbol::N(e), Symbol::T(Tok::RParen)])
        .alt([Symbol::T(Tok::Id)]);

    Arc::new(builder.build().unwrap())
}

/// `S → 'A' S | ε` (right-recursive)
#[must_use]
pub fn right_recursive_n_as() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::A), Symbol::N(s)])
        .alt([]);
    Arc::new(builder.build().unwrap())
}

/// `S → '(' S ')' S | ε`
#[must_use]
pub fn dyck_language() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([
            Symbol::T(Tok::LParen),
            Symbol::N(s),
            Symbol::T(Tok::RParen),
            Symbol::N(s),
        ])
        .alt([]);
    Arc::new(builder.build().unwrap())
}

/// Ambiguous addition grammar: `S → S + S | id`
#[must_use]
pub fn ambiguous_addition_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::N(s), Symbol::T(Tok::Plus), Symbol::N(s)])
        .alt([Symbol::T(Tok::Id)]);
    Arc::new(builder.build().unwrap())
}

/// Unambiguous parentheses grammar: `S → ( S ) | ε`
#[must_use]
pub fn parentheses_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    builder
        .rule(s)
        .rhs([Symbol::T(Tok::LParen), Symbol::N(s), Symbol::T(Tok::RParen)])
        .alt([]);
    Arc::new(builder.build().unwrap())
}

/// LL(1) expression grammar: `S → S + E | E; E → id | ( S )`
#[must_use]
pub fn ll1_expr_grammar() -> Arc<Grammar<Tok>> {
    let mut builder = GrammarBuilder::new("S").unwrap();
    let s = builder.start();
    let e = builder.nt("E").unwrap();

    builder
        .rule(s)
        .rhs([Symbol::N(s), Symbol::T(Tok::Plus), Symbol::N(e)])
        .alt([Symbol::N(e)]);

    builder.rule(e).rhs([Symbol::T(Tok::Id)]).alt([
        Symbol::T(Tok::LParen),
        Symbol::N(s),
        Symbol::T(Tok::RParen),
    ]);

    Arc::new(builder.build().unwrap())
}

// -----------------------------------------------------------------------------
// Token sequences
// -----------------------------------------------------------------------------

/// Tokens for the ambiguous addition grammar: `id + id + id`.
#[must_use]
pub fn ambiguous_addition_tokens() -> Vec<Tok> {
    vec![Tok::Id, Tok::Plus, Tok::Id, Tok::Plus, Tok::Id]
}

/// Tokens for the simple parentheses grammar: `( ( ) )`.
#[must_use]
pub fn simple_parentheses_tokens() -> Vec<Tok> {
    vec![Tok::LParen, Tok::LParen, Tok::RParen, Tok::RParen]
}

/// Tokens for the LL(1) expression grammar: `( id ) + id`.
#[must_use]
pub fn ll1_expr_tokens() -> Vec<Tok> {
    vec![Tok::LParen, Tok::Id, Tok::RParen, Tok::Plus, Tok::Id]
}

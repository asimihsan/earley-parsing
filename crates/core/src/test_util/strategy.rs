// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use crate::grammar::{NonTerm, Production, Symbol};
use crate::hasher::HashSet;
use proptest::prelude::*;

// Reuse the token enum defined in the parent module so we do not expose a
// duplicate public type.  All proptest strategies refer to this alias.
use super::Tok;

fn nt(i: usize) -> NonTerm {
    NonTerm::new(i)
}

/// Helper: pick a NT id inside range [0, `nt_count`).
fn nt_id(nt_count: usize) -> impl Strategy<Value = NonTerm> {
    (0..nt_count).prop_map(NonTerm::new)
}

/// 4.1  Canonical grammars hard‑coded
fn canonical_grammar_strategy() -> impl Strategy<Value = Vec<Production<Tok>>> {
    prop_oneof![
        Just(vec![
            // B -> ( B ) B | ε
            Production::new(
                nt(0),
                [
                    Symbol::T(Tok::LParen),
                    Symbol::N(nt(0)),
                    Symbol::T(Tok::RParen),
                    Symbol::N(nt(0))
                ]
            ),
            Production::new(nt(0), [])
        ]),
        Just(vec![
            // S -> a S b | ε  (encode a≈Tok::A, b≈Tok::B)
            Production::new(
                nt(0),
                [Symbol::T(Tok::A), Symbol::N(nt(0)), Symbol::T(Tok::B)],
            ),
            Production::new(nt(0), [])
        ]),
        Just(vec![
            // D -> D D | d | ε  (d≈Tok::Id)
            Production::new(nt(0), [Symbol::N(nt(0)), Symbol::N(nt(0))]),
            Production::new(nt(0), [Symbol::T(Tok::Id)]),
            Production::new(nt(0), [])
        ]),
        Just(vec![
            // If grammar (minimal variant with terminals)
            Production::new(
                nt(0),
                [
                    Symbol::T(Tok::A),
                    Symbol::N(nt(1)),
                    Symbol::T(Tok::B),
                    Symbol::N(nt(0))
                ]
            ), // if-then-else
            Production::new(nt(0), [Symbol::T(Tok::A), Symbol::N(nt(1))]), // if-then
            Production::new(nt(1), [Symbol::T(Tok::Id)])
        ]), // expr -> id
    ]
}

/// 4.2  Fully random but *small & well‑formed*
fn random_small_grammar_strategy() -> impl Strategy<Value = Vec<Production<Tok>>> {
    // 1-5 non-terminals
    (1usize..=5).prop_flat_map(|nt_count| {
        // 1-12 productions, but never more than nt_count entries in the map
        (1usize..=12, Just(nt_count)).prop_flat_map(move |(prod_count, ntc)| {
            // Use a tree-based shrinker: map from lhs to Vec<rhs>
            // Important: map size is min(prod_count, ntc) to avoid impossible constraints
            let map_size = prod_count.min(ntc);
            prop::collection::btree_map(
                0usize..ntc,
                prop::collection::vec(random_rhs_strategy(ntc), 1..=3),
                map_size,
            )
            .prop_map(move |map| {
                // Flatten map into Vec<Production<Tok>>
                let mut prods: Vec<Production<Tok>> = map
                    .into_iter()
                    .flat_map(|(lhs, rhss)| {
                        rhss.into_iter()
                            .map(move |rhs| Production::new(nt(lhs), rhs))
                    })
                    .collect();

                // Ensure at least one ε production ~50% of the time
                if prods.iter().all(|p: &Production<Tok>| !p.rhs.is_empty()) {
                    prods[0].rhs.clear();
                }

                // 1. Ensure every referenced non-terminal is defined
                prods = ensure_defined(prods, ntc);

                // 2. Guarantee at least one terminal-leading production
                if !prods.iter().any(Production::starts_with_terminal) {
                    prods[0].rhs = vec![Symbol::T(Tok::A)];
                }

                // 3. Deduplicate productions
                prods = dedup(prods);

                prods
            })
        })
    })
}

/// Helper: generate a random RHS for a production.
fn random_rhs_strategy(nt_count: usize) -> impl Strategy<Value = Vec<Symbol<Tok>>> {
    prop::collection::vec(random_symbol_strategy(nt_count), 0..=4)
}

/// Ensure every referenced non-terminal is defined by at least one production.
fn ensure_defined(mut prods: Vec<Production<Tok>>, nt_count: usize) -> Vec<Production<Tok>> {
    let defined: HashSet<_> = prods.iter().map(|p| p.lhs).collect();
    for idx in 0..nt_count {
        let nt = nt(idx);
        if !defined.contains(&nt) {
            // ε-production keeps the grammar total size small and shrinks well.
            prods.push(Production::new(nt, []));
        }
    }
    prods
}

/// Deduplicate productions by (lhs, rhs).
fn dedup(mut prods: Vec<Production<Tok>>) -> Vec<Production<Tok>> {
    let mut seen = HashSet::default();
    prods.retain(|p| seen.insert((p.lhs, p.rhs.clone())));
    prods
}

/// Generates either a terminal or non‑terminal.
fn random_symbol_strategy(nt_count: usize) -> impl Strategy<Value = Symbol<Tok>> {
    prop_oneof![
        // 60% terminals, uniformly picked from a small set
        60 => prop_oneof![
            Just(Symbol::T(Tok::A)),
            Just(Symbol::T(Tok::B)),
            Just(Symbol::T(Tok::Plus)),
            Just(Symbol::T(Tok::Star)),
            Just(Symbol::T(Tok::Id)),
        ],
        // 40%
        40 => nt_id(nt_count).prop_map(Symbol::N),
    ]
}

/// Public re‑export used by tests.
pub fn arb_small_grammar() -> impl Strategy<Value = Vec<Production<Tok>>> {
    prop_oneof![
        20 => canonical_grammar_strategy(),
        80 => random_small_grammar_strategy(),
    ]
}

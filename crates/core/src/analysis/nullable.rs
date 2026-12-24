// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Fast **nullable** fixed-point computation.
//!
//! A non-terminal *N* is *nullable* if it can derive the empty string (ε).
//! Knowing the nullable set lets the Earley predictor *skip over* leading ε
//! symbols – Aycock-Horspool optimisation – and is also useful for FIRST/FOLLOW
//! analysis.
//!
//! We expose a single `compute_nullable` helper that is generic over the token
//! type `T` so callers (grammar loader, unit tests) don't need to duplicate the
//! algorithm.

use crate::grammar::{NonTerm, Production, Symbol};
use crate::hasher::HashSet;

/// Compute the nullable set for the given productions.
#[must_use]
pub fn compute_nullable<T>(productions: &[Production<T>]) -> HashSet<NonTerm> {
    let mut nullable = HashSet::default();
    let mut changed = true;

    while changed {
        changed = false;
        for prod in productions {
            // A production is nullable if *all* RHS symbols are nullable.
            let rhs_nullable = prod.rhs.iter().all(|sym| match sym {
                Symbol::N(nt) => nullable.contains(nt),
                Symbol::T(_) => false,
            });
            if rhs_nullable && nullable.insert(prod.lhs) {
                changed = true;
            }
        }
    }

    nullable
}

#[allow(dead_code)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasher::HashSet;
    use crate::test_util::arb_small_grammar;
    use proptest::prelude::*;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    enum Tok {
        A,
        B,
    }

    fn nt(i: usize) -> NonTerm {
        NonTerm::new(i)
    }

    #[test]
    fn empty_rhs_makes_lhs_nullable() {
        // === given ===
        // A → ε
        let prods = vec![Production::<Tok>::new(nt(0), [])];

        // === when ===
        let set = compute_nullable(&prods);

        // === then ===
        assert!(set.contains(&nt(0)));
    }

    #[test]
    fn non_nullable_rhs_makes_lhs_not_nullable() {
        // === given ===
        // A → B
        let prods = vec![Production::<Tok>::new(nt(0), [Symbol::N(nt(1))])];

        // === when ===
        let set = compute_nullable(&prods);

        // === then ===
        assert!(!set.contains(&nt(0)));
        assert!(!set.contains(&nt(1)));
    }

    #[test]
    fn chain_nullable() {
        // === given ===
        // A → ε
        // B → A
        // C → B
        let prods = vec![
            Production::<Tok>::new(nt(0), []),
            Production::<Tok>::new(nt(1), [Symbol::N(nt(0))]),
            Production::<Tok>::new(nt(2), [Symbol::N(nt(1))]),
        ];

        // === when ===
        let set = compute_nullable(&prods);

        // === then ===
        assert!(set.contains(&nt(2))); // transitively nullable
    }

    proptest! {
        // If the nullable set is computed twice, it should be the same.
        #[test]
        fn idempotent_nullable(g in arb_small_grammar()) {
            // === given/when ===
            let once  = compute_nullable(&g);
            let twice = compute_nullable(&g);

            // === then ===
            prop_assert_eq!(once, twice);
        }

        // A production with only terminals is nullable **iff** it is empty.
        #[test]
        fn epsilon_only_if_empty_rhs(g in arb_small_grammar()) {
            let nullable = compute_nullable(&g);

            // Group productions by their LHS so we can reason about the non-terminal
            // as a *whole* (nullable is a property of the non-terminal, not of an
            // individual rule).
            let lhs_set: HashSet<_> = g.iter().map(|p| p.lhs).collect();

            for lhs in lhs_set {
                let prods_for_lhs = g.iter().filter(|p| p.lhs == lhs).collect::<Vec<_>>();

                // Premise: *every* rule for this LHS has a RHS made solely of
                // terminals and *none* of them are empty.  Under this premise the LHS
                // cannot be nullable because a terminal symbol is never nullable and
                // there is no ε-alternative available.
                let all_rhs_only_terminals = prods_for_lhs.iter().all(|p| {
                    !p.rhs.is_empty()
                        && p.rhs.iter().all(|sym| matches!(sym, Symbol::T(_)))
                });

                if all_rhs_only_terminals {
                    prop_assert!(!nullable.contains(&lhs));
                }
            }
        }
    }
}

// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Compute **FIRST** and **FOLLOW** sets for a context-free grammar.
//!
//! In grammar theory these two sets answer the question *"what tokens may
//! appear first / immediately after a non-terminal?"* and are the bedrock for
//! many classic algorithms: LL(1)/LR table generation, predictive error
//! recovery, nullable analysis – and, in our code-base, several **Earley
//! optimisations** (nullable-skip and Leo right-recursion need cheap access to
//! FIRST of a suffix).
//!
//! • **FIRST(A)**  –  the set of terminal kinds that can begin a string derived
//!   from non-terminal *A*.  We encode the ε (*empty string*) case explicitly
//!   with [`FirstSym::Eps`].
//! • **FOLLOW(A)** –  the set of terminal kinds that can follow *A* in *some*
//!   sentential form derived from the grammar *plus* the special end-of-input
//!   marker `$` (encoded as [`FollowSym::Eoi`]).
//!
//! The classic fixed-point algorithm runs in *cubic* worst-case time but
//! behaves *linear* on real-world grammars; we implement it almost verbatim so
//! the maths is transparent for learners.  The result is stored in
//! [`FirstFollow`] — two parallel `Vec<HashSet<_>>` tables keyed by
//! [`NonTerm`](crate::grammar::NonTerm). Accessors [`FirstFollow::first`] and
//! [`FirstFollow::follow`] keep the API ergonomic and type-safe.

#![allow(unused_variables)]

use tracing::trace;

use crate::grammar::Symbol;
use crate::{TokenKind, grammar::Grammar, hasher::HashSet};

/// Symbol in a FIRST set: either a terminal or ε.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FirstSym<T> {
    /// Terminal symbol that may begin the derivation.
    T(T),

    /// The empty string ε.
    Eps,
}

/// Symbol in a FOLLOW set: either a terminal or the end-of-input marker `$`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FollowSym<T> {
    /// Terminal that may appear immediately after the non-terminal.
    T(T),

    /// End-of-input marker `$` (conceptually one position past the last token).
    Eoi,
}

/// First/Follow sets for a grammar.
#[derive(Debug, Clone, Default)]
pub struct FirstFollow<T> {
    /// FIRST sets keyed by non-terminal id.
    pub first: Vec<HashSet<FirstSym<T>>>,

    /// FOLLOW sets keyed by non-terminal id.
    pub follow: Vec<HashSet<FollowSym<T>>>,
}

impl<T> FirstFollow<T> {
    /// Convenience accessor.
    #[inline]
    #[must_use]
    pub fn first(&self, nt: crate::grammar::NonTerm) -> &HashSet<FirstSym<T>> {
        &self.first[nt.index()]
    }

    /// Convenience accessor.
    #[inline]
    #[must_use]
    pub fn follow(&self, nt: crate::grammar::NonTerm) -> &HashSet<FollowSym<T>> {
        &self.follow[nt.index()]
    }
}

/// Compute **FIRST/FOLLOW** tables for an immutable [`Grammar`].
///
/// The function is *pure* – it allocates new hash-sets, fills them until a
/// fixed-point is reached, and returns the [`FirstFollow`] struct.  It makes
/// **no assumptions** about the grammar other than being context-free and
/// therefore works for left-/right-recursive and even ε-heavy grammars.
///
/// Complexity: worst-case `O(|P|·|NT|)` but typically linear in
/// `|P| + |NT|` because each terminal/non-terminal pair can enter a set only
/// once.
///
/// # Panics
/// Never panics.  Invalid non-terminals cannot appear because they are taken
/// directly from the grammar's own productions.
///
/// # Examples
/// ```rust
/// use earley_parsing_core::analysis::first_follow::{compute_first_follow, FirstSym};
/// use earley_parsing_core::grammar::{Grammar, Production, Symbol};
/// use std::fmt::{self, Display};
/// use std::hash::Hash;
///
/// // Minimal token enum for the example.
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// enum Tok { A }
///
/// // Implement `Display` so the enum satisfies the `TokenKind` bounds.
/// impl Display for Tok {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         write!(f, "{self:?}")
///     }
/// }
///
/// // Helper for non-terminal IDs (0, 1, …).
/// let mut builder = earley_parsing_core::grammar::GrammarBuilder::new("S").unwrap();
/// let s = builder.start();
/// builder.rule(s).rhs([Symbol::T(Tok::A)]);
/// let g: Grammar<Tok> = builder.build().unwrap();
/// let ff = compute_first_follow(&g);
/// assert!(ff.first(s).contains(&FirstSym::T(Tok::A)));
/// ```
#[allow(clippy::too_many_lines)]
pub fn compute_first_follow<T>(g: &Grammar<T>) -> FirstFollow<T>
where
    T: TokenKind,
{
    // -------- determine how many NonTerms we must accommodate --------
    // `prods_by_lhs.len()` counts only non-terminals that appear on the *left-hand side*.
    // A grammar may reference additional non-terminals solely on the RHS, giving them
    // numeric ids ≥ len(prods_by_lhs).  We therefore scan every production once to
    // compute `max_nt` and size the tables to `max_nt + 1`.
    trace!("computing FIRST/FOLLOW sets for grammar");
    let mut max_nt: usize = g.start.index();
    for p in &g.productions {
        let lhs_idx = p.lhs.index();
        if lhs_idx > max_nt {
            max_nt = lhs_idx;
        }
        for sym in &p.rhs {
            if let Symbol::N(nt) = sym
                && nt.index() > max_nt
            {
                max_nt = nt.index();
            }
        }
    }
    let nt_count = max_nt + 1; // valid indices are 0..=max_nt inclusive

    // ---------- FIRST ----------
    let mut first: Vec<HashSet<FirstSym<T>>> = vec![HashSet::default(); nt_count];

    // seed terminals that appear at RHS[0]
    for p in &g.productions {
        if let Some(Symbol::T(t)) = p.rhs.first() {
            first[p.lhs.index()].insert(FirstSym::T(*t));
        }
    }

    // helper: insert elements and return true if any new element added
    let changed_first = |set: &mut HashSet<FirstSym<T>>, add: &HashSet<FirstSym<T>>| {
        let mut any = false;
        for x in add {
            if set.insert(*x) {
                any = true;
            }
        }
        any
    };

    let mut updated = true;
    while updated {
        updated = false;
        for p in &g.productions {
            let mut eps_in_prefix = true;
            for sym in &p.rhs {
                match sym {
                    Symbol::T(t) => {
                        updated |= first[p.lhs.index()].insert(FirstSym::T(*t));
                        eps_in_prefix = false;
                        break;
                    }
                    Symbol::N(nt) => {
                        // FIRST(B) \ {ε}
                        let tmp: HashSet<_> = first[nt.index()]
                            .iter()
                            .filter(|s| !matches!(s, FirstSym::Eps))
                            .copied()
                            .collect();
                        updated |= changed_first(&mut first[p.lhs.index()], &tmp);
                        if !first[nt.index()].contains(&FirstSym::Eps) {
                            eps_in_prefix = false;
                            break;
                        }
                    }
                }
            }
            if eps_in_prefix {
                updated |= first[p.lhs.index()].insert(FirstSym::Eps);
            }
        }
    }

    // ---------- FOLLOW ----------
    let mut follow: Vec<HashSet<FollowSym<T>>> = vec![HashSet::default(); nt_count];
    follow[g.start.index()].insert(FollowSym::Eoi); // $ into FOLLOW(start)

    // helper for FOLLOW sets
    let changed_follow = |set: &mut HashSet<FollowSym<T>>, add: &HashSet<FollowSym<T>>| {
        let mut any = false;
        for x in add {
            if set.insert(*x) {
                any = true;
            }
        }
        any
    };

    updated = true;
    while updated {
        updated = false;
        for p in &g.productions {
            // walk rhs right -> left
            let mut trailer = follow[p.lhs.index()].clone();
            for sym in p.rhs.iter().rev() {
                match sym {
                    Symbol::N(b) => {
                        updated |= changed_follow(&mut follow[b.index()], &trailer);
                        // FIRST(β)
                        let first_of_nt: HashSet<FollowSym<T>> = first[b.index()]
                            .iter()
                            .filter_map(|s| match s {
                                FirstSym::T(t) => Some(FollowSym::T(*t)),
                                FirstSym::Eps => None,
                            })
                            .collect();
                        if first[b.index()].contains(&FirstSym::Eps) {
                            // keep trailer for next iteration
                        } else {
                            trailer.clone_from(&first_of_nt);
                        }
                        trailer.extend(first_of_nt);
                    }
                    Symbol::T(t) => {
                        trailer.clear();
                        trailer.insert(FollowSym::T(*t));
                    }
                }
            }
        }
    }

    FirstFollow { first, follow }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TokenKind;
    use crate::analysis::nullable as nullable_analysis;
    use crate::grammar::Production;
    use crate::test_util::Tok;
    use proptest::prelude::*;

    fn nt(i: usize) -> crate::grammar::NonTerm {
        crate::grammar::NonTerm::new(i)
    }

    #[test]
    fn first_simple_terminal() {
        // S -> 'A'
        let g = Grammar::new(nt(0), &[Production::new(nt(0), [Symbol::T(Tok::A)])]);
        let ff = compute_first_follow(&g);
        assert!(ff.first(nt(0)).contains(&FirstSym::T(Tok::A)));
        assert!(!ff.first(nt(0)).contains(&FirstSym::Eps));
    }

    #[test]
    fn first_nullable_chain() {
        // A -> ε ; B -> A
        let g = Grammar::new(
            nt(0),
            &[
                Production::<Tok>::new(nt(0), []), // ε
                Production::<Tok>::new(nt(1), [Symbol::N(nt(0))]),
            ],
        );
        let ff = compute_first_follow(&g);
        assert!(ff.first(nt(0)).contains(&FirstSym::Eps));
        assert!(ff.first(nt(1)).contains(&FirstSym::Eps));
    }

    #[test]
    fn follow_end_of_input() {
        // S -> A ; A -> 'A'
        let g = Grammar::new(
            nt(0),
            &[
                Production::<Tok>::new(nt(0), [Symbol::N(nt(1))]),
                Production::<Tok>::new(nt(1), [Symbol::T(Tok::A)]),
            ],
        );
        let ff = compute_first_follow(&g);
        assert!(ff.follow(nt(0)).contains(&FollowSym::Eoi));
        assert!(ff.follow(nt(1)).contains(&FollowSym::Eoi)); // because A is at end of S-production
    }

    // ---------------- Property-based tests ----------------
    proptest! {
        /// Idempotence: FIRST/FOLLOW computation is deterministic.
        #[test]
        fn prop_idempotent(prods in crate::test_util::arb_small_grammar()) {
            let grammar = Grammar::new(nt(0), prods);
            let ff1 = compute_first_follow(&grammar);
            let ff2 = compute_first_follow(&grammar);
            prop_assert_eq!(ff1.first, ff2.first);
            prop_assert_eq!(ff1.follow, ff2.follow);
        }

        /// FIRST-nullable equivalence: ε is in FIRST(X) iff X is nullable.
        #[test]
        fn prop_first_nullable_equiv(prods in crate::test_util::arb_small_grammar()) {
            crate::test_util::init_tracing();

            trace!("prods: {:?}", prods);

            let grammar = Grammar::new(nt(0), prods);
            let ff = compute_first_follow(&grammar);
            let nullable_set = nullable_analysis::compute_nullable(&grammar.productions);
            for idx in 0..ff.first.len() {
                let nt = crate::grammar::NonTerm::new(idx);
                let eps_in_first = ff.first(nt).contains(&FirstSym::Eps);
                let nt_nullable = nullable_set.contains(&nt);
                prop_assert_eq!(eps_in_first, nt_nullable);
            }
        }

        /// FOLLOW rule 1: For A → α B β (β ≠ ε) every terminal in FIRST(β)\{ε} is in FOLLOW(B).
        #[test]
        #[allow(clippy::items_after_statements)]
        fn prop_follow_rule1(prods in crate::test_util::arb_small_grammar()) {
            crate::test_util::init_tracing();

            trace!("prods: {:?}", prods);

            // helper: FIRST of a sequence
            fn first_seq<T: TokenKind>(
                seq: &[Symbol<T>],
                ff: &FirstFollow<T>,
            ) -> HashSet<FirstSym<T>> {
                let mut out: HashSet<FirstSym<T>> = HashSet::default();
                for sym in seq {
                    match sym {
                        Symbol::T(t) => {
                            out.insert(FirstSym::T(*t));
                            return out;
                        }
                        Symbol::N(nt) => {
                            for s in &ff.first[nt.index()] {
                                if let FirstSym::T(tok) = s {
                                    out.insert(FirstSym::T(*tok));
                                }
                            }
                            if !ff.first[nt.index()].contains(&FirstSym::Eps) {
                                return out;
                            }
                        }
                    }
                }
                out.insert(FirstSym::Eps);
                out
            }

            let grammar = Grammar::new(nt(0), prods);
            let ff = compute_first_follow(&grammar);
            let nullable_set = nullable_analysis::compute_nullable(&grammar.productions);

            for p in &grammar.productions {
                for (idx, sym) in p.rhs.iter().enumerate() {
                    if let Symbol::N(b) = sym {
                        let beta = &p.rhs[idx+1..];
                        if beta.is_empty() { continue; }
                        let first_beta = first_seq(beta, &ff);
                        for f in first_beta {
                            if let FirstSym::T(tok) = f {
                                prop_assert!(ff.follow(*b).contains(&FollowSym::T(tok)), "FOLLOW rule 1 violated");
                            }
                        }
                    }
                }
            }
        }

        /// FOLLOW rule 2: If β ⇒* ε then FOLLOW(A) ⊆ FOLLOW(B) for A → α B β.
        #[test]
        fn prop_follow_rule2(prods in crate::test_util::arb_small_grammar()) {
            // helper to check if sequence nullable
            fn seq_nullable<T>(
                seq: &[Symbol<T>],
                nullable: &crate::hasher::HashSet<crate::grammar::NonTerm>,
            ) -> bool {
                seq.iter().all(|s| match s {
                    Symbol::N(nt) => nullable.contains(nt),
                    Symbol::T(_) => false,
                })
            }

            let grammar = Grammar::new(nt(0), prods);
            let ff = compute_first_follow(&grammar);
            let nullable_set = nullable_analysis::compute_nullable(&grammar.productions);

            for p in &grammar.productions {
                let a = p.lhs;
                for (idx, sym) in p.rhs.iter().enumerate() {
                    if let Symbol::N(b) = sym {
                        let beta = &p.rhs[idx+1..];
                        if seq_nullable(beta, &nullable_set) {
                            for f in ff.follow(a) {
                                prop_assert!(ff.follow(*b).contains(f), "FOLLOW rule 2 violated");
                            }
                        }
                    }
                }
            }
        }

        /// Safety: every non-terminal that appears anywhere in the grammar must be
        /// a valid index into the `first` / `follow` tables.
        #[test]
        fn prop_table_covers_all_ids(prods in crate::test_util::arb_small_grammar()) {
            let g = Grammar::new(nt(0), prods);
            let ff = compute_first_follow(&g);

            let max_idx_seen = g.productions.iter().flat_map(|p| {
                std::iter::once(p.lhs).chain(
                    p.rhs.iter().filter_map(|s| if let Symbol::N(nt) = s { Some(*nt) } else { None })
                )
            }).max().unwrap_or(crate::grammar::NonTerm::new(0));

            prop_assert!(max_idx_seen.index() < ff.first.len());
            prop_assert!(max_idx_seen.index() < ff.follow.len());
        }
    }
}

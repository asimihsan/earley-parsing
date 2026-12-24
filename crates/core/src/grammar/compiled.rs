// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;
use crate::analysis::nullable;
use crate::hasher::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use std::fmt;

use super::{NonTerm, NonTermMeta, Production, Symbol};

/// Immutable, indexed context-free grammar prepared for Earley parsing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Grammar<T> {
    /// Start symbol (must be a non-terminal present in `productions`).
    pub start: NonTerm,

    /// Flat list of all productions.
    pub productions: Vec<Production<T>>,

    /// For fast access: map each non-terminal to the indices of its productions.
    pub prods_by_lhs: HashMap<NonTerm, Vec<usize>>,

    /// Pre-computed nullable set using the Aycock-Horspool fixed-point.
    pub nullable: HashSet<NonTerm>,

    /// Names for non-terminal symbols.
    pub names: Vec<String>,

    /// Per-nonterminal metadata. Indexed by `NonTerm::index()`.
    pub nonterm_meta: Vec<NonTermMeta>,
}

impl<T> Grammar<T>
where
    T: TokenKind,
{
    /// Build a Grammar and pre-compute helper indexes.
    #[must_use]
    pub fn new(start: NonTerm, productions: impl AsRef<[Production<T>]>) -> Self {
        let meta_len = required_nonterm_len(start, productions.as_ref(), 0);
        let nonterm_meta = vec![NonTermMeta::default(); meta_len];

        let mut prods_by_lhs: HashMap<NonTerm, Vec<usize>> = HashMap::default();
        for (idx, prod) in productions.as_ref().iter().enumerate() {
            prods_by_lhs.entry(prod.lhs).or_default().push(idx);
        }

        let nullable = nullable::compute_nullable(productions.as_ref());

        Self {
            start,
            productions: productions.as_ref().to_vec(),
            prods_by_lhs,
            nullable,
            names: Vec::new(),
            nonterm_meta,
        }
    }

    /// Build a Grammar with custom names and pre-compute helper indexes.  
    #[must_use]
    pub fn with_names<S: AsRef<str>>(
        start: NonTerm,
        productions: impl AsRef<[Production<T>]>,
        names: impl AsRef<[S]>,
    ) -> Self {
        let name_strings: Vec<String> = names
            .as_ref()
            .iter()
            .map(|s| s.as_ref().to_string())
            .collect();

        let meta_len = required_nonterm_len(start, productions.as_ref(), name_strings.len());
        let nonterm_meta = vec![NonTermMeta::default(); meta_len];

        let mut prods_by_lhs: HashMap<NonTerm, Vec<usize>> = HashMap::default();
        for (idx, prod) in productions.as_ref().iter().enumerate() {
            prods_by_lhs.entry(prod.lhs).or_default().push(idx);
        }

        let nullable = nullable::compute_nullable(productions.as_ref());

        Self {
            start,
            productions: productions.as_ref().to_vec(),
            prods_by_lhs,
            nullable,
            names: name_strings,
            nonterm_meta,
        }
    }

    /// Build a Grammar with custom names and per-nonterminal metadata.
    ///
    /// `nonterm_meta` is indexed by `NonTerm::index()`. If it is shorter than
    /// the required size implied by the productions, it will be extended with
    /// default metadata.
    #[must_use]
    pub fn with_names_and_meta<S: AsRef<str>>(
        start: NonTerm,
        productions: impl AsRef<[Production<T>]>,
        names: impl AsRef<[S]>,
        nonterm_meta: impl AsRef<[NonTermMeta]>,
    ) -> Self {
        let name_strings: Vec<String> = names
            .as_ref()
            .iter()
            .map(|s| s.as_ref().to_string())
            .collect();

        let mut meta: Vec<NonTermMeta> = nonterm_meta.as_ref().to_vec();
        let required_len = required_nonterm_len(start, productions.as_ref(), name_strings.len());
        if meta.len() < required_len {
            meta.resize(required_len, NonTermMeta::default());
        }

        let mut prods_by_lhs: HashMap<NonTerm, Vec<usize>> = HashMap::default();
        for (idx, prod) in productions.as_ref().iter().enumerate() {
            prods_by_lhs.entry(prod.lhs).or_default().push(idx);
        }

        let nullable = nullable::compute_nullable(productions.as_ref());

        Self {
            start,
            productions: productions.as_ref().to_vec(),
            prods_by_lhs,
            nullable,
            names: name_strings,
            nonterm_meta: meta,
        }
    }

    /// Get a reference to the list of productions.
    #[must_use]
    pub fn prods(&self) -> &[Production<T>] {
        &self.productions
    }

    /// Get a pretty name for a non-terminal symbol.
    ///
    /// Uses custom names if provided, otherwise falls back to `S{idx}`.
    #[must_use]
    pub fn pretty_nt(&self, nt: NonTerm) -> String {
        let idx = nt.index();
        self.names
            .get(idx)
            .cloned()
            .unwrap_or_else(|| format!("S{idx}"))
    }

    /// Get a pretty string representation of a symbol.
    #[must_use]
    pub fn pretty_sym(&self, sym: &Symbol<T>) -> String {
        match sym {
            Symbol::N(nt) => self.pretty_nt(*nt),
            Symbol::T(t) => format!("{t}"),
        }
    }

    /// `true` if the non-terminal was generated internally by a builder helper.
    #[must_use]
    pub fn is_internal(&self, nt: NonTerm) -> bool {
        self.nonterm_meta
            .get(nt.index())
            .copied()
            .unwrap_or_default()
            .is_internal
    }

    /// Get a reference to the list of production indices for the given non-terminal.
    #[inline]
    #[must_use]
    pub fn prod_ids_of(&self, nt: NonTerm) -> Option<&[usize]> {
        self.prods_by_lhs.get(&nt).map(|v| &v[..])
    }

    /// Convert the grammar to a human-readable EBNF representation.
    ///
    /// Productions are displayed in the form `LHS ::= RHS | RHS | ...`
    /// where multiple alternatives for the same left-hand side are separated by ` | `.
    /// Empty productions are represented as `ε`.
    ///
    /// # Example
    /// ```
    /// # use earley_parsing_core::grammar::{GrammarBuilder, Symbol};
    /// # use earley_parsing_core::test_util::Tok;
    /// let mut builder = GrammarBuilder::new("S0").unwrap();
    /// let s0 = builder.start();
    /// let s1 = builder.nt("S1").unwrap();
    /// builder.rule(s0).rhs([Symbol::T(Tok::A)]).alt([Symbol::T(Tok::B)]);
    /// builder.rule(s1).rhs([Symbol::N(s0), Symbol::T(Tok::C)]);
    /// let grammar = builder.build().unwrap();
    /// let ebnf = grammar.to_ebnf();
    /// assert!(ebnf.contains("S0 ::= a | b"));
    /// assert!(ebnf.contains("S1 ::= S0 c"));
    /// ```
    #[must_use]
    pub fn to_ebnf(&self) -> String {
        let mut result = Vec::new();

        // Get all non-terminals that have productions, sorted for consistency
        let mut nts: Vec<_> = self.prods_by_lhs.keys().copied().collect();
        nts.sort_unstable();

        for nt in nts {
            let nt_name = self.pretty_nt(nt);
            let prod_indices = &self.prods_by_lhs[&nt];

            // Collect all RHS alternatives for this non-terminal
            let alternatives: Vec<String> = prod_indices
                .iter()
                .map(|&idx| {
                    let prod = &self.productions[idx];
                    if prod.rhs.is_empty() {
                        "ε".to_string()
                    } else {
                        prod.rhs
                            .iter()
                            .map(|sym| self.pretty_sym(sym))
                            .collect::<Vec<_>>()
                            .join(" ")
                    }
                })
                .collect();

            // Join alternatives with " | "
            let rhs = alternatives.join(" | ");
            result.push(format!("{nt_name} ::= {rhs}"));
        }

        result.join("\n")
    }
}

fn required_nonterm_len<T: TokenKind>(
    start: NonTerm,
    productions: &[Production<T>],
    names_len: usize,
) -> usize {
    let mut max_idx = start.index();
    for prod in productions {
        max_idx = max_idx.max(prod.lhs.index());
        for sym in &prod.rhs {
            if let Symbol::N(nt) = sym {
                max_idx = max_idx.max(nt.index());
            }
        }
    }

    (max_idx + 1).max(names_len)
}

impl<T> fmt::Display for Grammar<T>
where
    T: TokenKind,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_ebnf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::{Tok, arb_small_grammar};
    use proptest::prelude::*;

    fn nt(i: usize) -> NonTerm {
        NonTerm::new(i)
    }

    #[test]
    fn prods_by_lhs_mapping() {
        let prods = vec![
            Production::new(nt(0), [Symbol::T(Tok::A)]),
            Production::new(nt(0), [Symbol::T(Tok::B)]),
            Production::new(nt(1), [Symbol::N(nt(0))]),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        assert_eq!(g.prods_by_lhs[&nt(0)].len(), 2);
        assert_eq!(g.prods_by_lhs[&nt(1)].len(), 1);
    }

    #[test]
    fn nullable_fixed_point() {
        // S -> ε | S
        let prods = vec![
            Production::new(nt(0), []), // ε
            Production::new(nt(1), [Symbol::N(nt(0))]),
        ];
        let g = Grammar::<Tok>::new(nt(1), prods);
        assert!(g.nullable.contains(&nt(0)));
        assert!(g.nullable.contains(&nt(1)));
    }

    proptest! {
        #[test]
        fn nullable_is_idempotent(g in arb_small_grammar()) {
            let once = nullable::compute_nullable(&g);
            let twice = nullable::compute_nullable(&g);
            prop_assert_eq!(once, twice);
        }

        /// A production with only terminals is nullable **iff** it is empty.
        #[test]
        fn rhs_all_terminals_not_nullable(len in 0usize..8) {
            let rhs: Vec<Symbol<Tok>> = (0..len).map(|_| Symbol::T(Tok::A)).collect();
            let prod = Production { lhs: nt(0), rhs: rhs.clone() };
            let g = Grammar::<Tok>::new(nt(0), vec![prod]);
            if rhs.is_empty() {
                prop_assert!(g.nullable.contains(&nt(0)));
            } else {
                prop_assert!(!g.nullable.contains(&nt(0)));
            }
        }
    }

    #[test]
    fn to_ebnf_simple_grammar() {
        let prods = vec![Production::new(nt(0), [Symbol::T(Tok::A)])];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();
        assert_eq!(ebnf, "S0 ::= a");
    }

    #[test]
    fn to_ebnf_multiple_alternatives() {
        let prods = vec![
            Production::new(nt(0), [Symbol::T(Tok::A)]),
            Production::new(nt(0), [Symbol::T(Tok::B)]),
            Production::new(nt(0), [Symbol::T(Tok::C)]),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();
        assert_eq!(ebnf, "S0 ::= a | b | c");
    }

    #[test]
    fn to_ebnf_epsilon_production() {
        let prods = vec![
            Production::new(nt(0), []), // epsilon production
            Production::new(nt(0), [Symbol::T(Tok::A)]),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();
        assert_eq!(ebnf, "S0 ::= ε | a");
    }

    #[test]
    fn to_ebnf_mixed_symbols() {
        let prods = vec![
            Production::new(nt(0), [Symbol::N(nt(1)), Symbol::T(Tok::A)]),
            Production::new(nt(1), [Symbol::T(Tok::B)]),
            Production::new(nt(1), [Symbol::T(Tok::C), Symbol::N(nt(0))]),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();

        // Productions should be sorted by non-terminal ID
        let expected = "S0 ::= S1 a\nS1 ::= b | c S0";
        assert_eq!(ebnf, expected);
    }

    #[test]
    fn to_ebnf_multiple_symbols_in_rhs() {
        let prods = vec![
            Production::new(
                nt(0),
                [Symbol::T(Tok::A), Symbol::T(Tok::B), Symbol::T(Tok::C)],
            ),
            Production::new(
                nt(1),
                [Symbol::N(nt(0)), Symbol::T(Tok::A), Symbol::N(nt(0))],
            ),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();

        let expected = "S0 ::= a b c\nS1 ::= S0 a S0";
        assert_eq!(ebnf, expected);
    }

    #[test]
    fn to_ebnf_empty_grammar() {
        let prods: Vec<Production<Tok>> = vec![];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();
        assert_eq!(ebnf, "");
    }

    #[test]
    fn to_ebnf_consistent_ordering() {
        // Test that non-terminals are always sorted consistently
        let prods = vec![
            Production::new(nt(2), [Symbol::T(Tok::A)]),
            Production::new(nt(0), [Symbol::T(Tok::B)]),
            Production::new(nt(1), [Symbol::T(Tok::C)]),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();

        // Should be ordered S0, S1, S2
        let expected = "S0 ::= b\nS1 ::= c\nS2 ::= a";
        assert_eq!(ebnf, expected);
    }

    #[test]
    fn display_trait_implementation() {
        let prods = vec![
            Production::new(nt(0), [Symbol::T(Tok::A)]),
            Production::new(nt(0), [Symbol::T(Tok::B)]),
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);

        // Test that Display trait works
        let display_output = format!("{g}");
        let ebnf_output = g.to_ebnf();
        assert_eq!(display_output, ebnf_output);
        assert_eq!(display_output, "S0 ::= a | b");
    }

    #[test]
    fn to_ebnf_complex_grammar() {
        // Test a more realistic grammar: S -> S + T | T, T -> T * F | F, F -> ( S ) | id
        let prods = vec![
            Production::new(
                nt(0),
                [Symbol::N(nt(0)), Symbol::T(Tok::A), Symbol::N(nt(1))],
            ), // S -> S + T
            Production::new(nt(0), [Symbol::N(nt(1))]), // S -> T
            Production::new(
                nt(1),
                [Symbol::N(nt(1)), Symbol::T(Tok::B), Symbol::N(nt(2))],
            ), // T -> T * F
            Production::new(nt(1), [Symbol::N(nt(2))]), // T -> F
            Production::new(
                nt(2),
                [Symbol::T(Tok::C), Symbol::N(nt(0)), Symbol::T(Tok::C)],
            ), // F -> ( S )
            Production::new(nt(2), [Symbol::T(Tok::A)]), // F -> id
        ];
        let g = Grammar::<Tok>::new(nt(0), prods);
        let ebnf = g.to_ebnf();

        let expected = "S0 ::= S0 a S1 | S1\nS1 ::= S1 b S2 | S2\nS2 ::= c S0 c | a";
        assert_eq!(ebnf, expected);
    }
}

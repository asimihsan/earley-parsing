// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::earley::item::Item;
use crate::grammar::{Grammar, NonTerm, Symbol};
use crate::hasher::HashSet;
use crate::token::TokenKind;

/// One grammar slot that expected a terminal at the rejection position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpectedTerminal<T> {
    /// The terminal at the dot.
    pub kind: T,
    /// The nonterminal on the left-hand side of the production.
    pub nonterminal: NonTerm,
    /// Index of the production in the grammar used for parsing.
    pub production: usize,
    /// Zero-based index of the terminal within that production.
    pub slot: usize,
}

#[derive(Debug)]
pub struct RejectionInfo<T> {
    pub position: usize,
    pub kinds: Vec<T>,
    pub origins: Vec<ExpectedTerminal<T>>,
}

impl<T: TokenKind> RejectionInfo<T> {
    pub fn from_items<'a>(
        position: usize,
        grammar: &Grammar<T>,
        items: impl IntoIterator<Item = &'a Item>,
    ) -> Self {
        let mut kinds = HashSet::default();
        let mut origins = Vec::new();
        for item in items {
            if let Some(Symbol::T(kind)) = item.next_symbol(grammar) {
                kinds.insert(*kind);
                origins.push(ExpectedTerminal {
                    kind: *kind,
                    nonterminal: grammar.productions[item.prod].lhs,
                    production: item.prod,
                    slot: item.dot,
                });
            }
        }
        let mut kinds: Vec<_> = kinds.into_iter().collect();
        kinds.sort_by_key(ToString::to_string);
        origins.sort_by_key(|origin| (origin.production, origin.slot));
        origins.dedup();
        Self {
            position,
            kinds,
            origins,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GrammarBuilder, test_util::Tok};
    use proptest::prelude::*;
    use std::collections::BTreeSet;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(32))]
        #[test]
        fn expectation_slots_ignore_item_order_and_start_columns(
            activations in proptest::collection::vec((0..2usize, 0..2usize, 0..5usize), 1..24),
        ) {
            let mut builder = GrammarBuilder::new("start").expect("valid grammar name");
            let start = builder.start();
            builder.rule(start)
                .rhs([Symbol::T(Tok::A), Symbol::T(Tok::B)])
                .alt([Symbol::T(Tok::B), Symbol::T(Tok::A)]);
            let grammar = builder.build().expect("two distinct start rules");
            let items: Vec<_> = activations.iter().map(|&(production, slot, origin)| {
                Item { dot: slot, ..Item::seed(production, origin) }
            }).collect();
            let forward = RejectionInfo::from_items(5, &grammar, &items);
            let reverse = RejectionInfo::from_items(5, &grammar, items.iter().rev());
            let expected: BTreeSet<_> = activations.iter().map(|&(production, slot, _)| (production, slot)).collect();
            let observed: Vec<_> = forward.origins.iter().map(|item| (item.production, item.slot)).collect();
            prop_assert_eq!(observed, expected.into_iter().collect::<Vec<_>>());
            prop_assert_eq!(forward.origins, reverse.origins);
            prop_assert_eq!(forward.kinds, reverse.kinds);
        }
    }
}

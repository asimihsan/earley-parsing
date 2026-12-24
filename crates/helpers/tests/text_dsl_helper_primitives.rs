// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Integration coverage for query token cohorts and newline-sensitive token boundaries.

#![allow(clippy::unwrap_used)]

use earley_parsing_helpers::lex::{
    GapInfo, GapValidationError, TriviaScanConfig, are_offsets_adjacent, skip_trivia_and_affixes,
    validate_adjacent_offsets, validate_same_line_without_semicolon, validate_semicolon_free_gap,
};
use earley_parsing_helpers::local_lexing::{
    LexConfigBuilder, keyword_ident_cohort, operator_family_cohort,
};
use proptest::prelude::*;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum QueryToken {
    Ident,
    Select,
    Where,
    Eq,
    EqEq,
    EqEqEq,
}

impl fmt::Display for QueryToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

#[test]
fn query_lexer_keeps_the_cohorts_and_priorities_in_order() {
    use QueryToken::{Eq, EqEq, EqEqEq, Ident, Select, Where};

    let config = LexConfigBuilder::new()
        .add_keyword_ident_cohort(Ident, [Where, Ident, Select, Where])
        .add_operator_cohort([EqEq, Eq, EqEqEq, EqEq])
        .add_priorities([(EqEqEq, 30), (EqEq, 20)])
        .build();

    assert_eq!(
        config.cohorts,
        [vec![Ident, Where, Select], vec![EqEq, Eq, EqEqEq]]
    );
    assert_eq!(config.priorities, [(EqEqEq, 30), (EqEq, 20)]);

    let manual = LexConfigBuilder::new()
        .add_cohort(keyword_ident_cohort(Ident, [Where, Ident, Select, Where]))
        .add_cohort(operator_family_cohort([EqEq, Eq, EqEqEq, EqEq]))
        .add_priority(EqEqEq, 30)
        .add_priority(EqEq, 20)
        .build();
    assert_eq!(manual.cohorts, config.cohorts);
    assert_eq!(manual.priorities, config.priorities);
}

fn order_by_first_position(alphabet: &[QueryToken], input: &[QueryToken]) -> Vec<QueryToken> {
    let mut positions: Vec<_> = alphabet
        .iter()
        .filter_map(|&token| {
            input
                .iter()
                .position(|&entry| entry == token)
                .map(|index| (index, token))
        })
        .collect();
    positions.sort_unstable_by_key(|&(index, _)| index);
    positions.into_iter().map(|(_, token)| token).collect()
}

proptest! {
    #[test]
    fn token_cohorts_match_first_occurrence_order(
        keywords in prop::collection::vec(prop::sample::select(vec![QueryToken::Ident, QueryToken::Select, QueryToken::Where]), 0..=12),
        operators in prop::collection::vec(prop::sample::select(vec![QueryToken::Eq, QueryToken::EqEq, QueryToken::EqEqEq]), 0..=12),
    ) {
        use QueryToken::{Eq, EqEq, EqEqEq, Ident, Select, Where};
        let mut expected_keywords = vec![Ident];
        expected_keywords.extend(order_by_first_position(&[Select, Where], &keywords));
        prop_assert_eq!(keyword_ident_cohort(Ident, keywords), expected_keywords);

        let expected_operators = order_by_first_position(&[Eq, EqEq, EqEqEq], &operators);
        prop_assert_eq!(operator_family_cohort(operators), expected_operators);
    }
}

#[test]
fn trivia_classification_distinguishes_same_line_from_adjacency() {
    let config = TriviaScanConfig {
        backslash_newline_continuations: true,
        ..TriviaScanConfig::default()
    };
    for (trivia, breaks, semicolon) in [
        ("", 0, false),
        (" \t", 0, false),
        ("/* commentaire */", 0, false),
        ("\r\n", 1, false),
        (";\r\n", 1, true),
        (";", 0, true),
        ("\\\r\n", 0, false),
    ] {
        let source = format!("é{trivia}x");
        let left_end = "é".len();
        let mut right_start = left_end;
        let mut gap = GapInfo::default();
        skip_trivia_and_affixes(
            source.as_bytes(),
            &mut right_start,
            &mut gap,
            config,
            |offset| offset,
        )
        .unwrap();

        assert_eq!(right_start, left_end + trivia.len(), "{trivia:?}");
        assert_eq!(gap.newlines_between, breaks, "{trivia:?}");
        assert_eq!(gap.preceded_by_semicolon, semicolon, "{trivia:?}");

        let same_line = match (breaks, semicolon) {
            (0, false) => Ok(()),
            (0, true) => Err(GapValidationError::SemicolonBetween),
            _ => Err(GapValidationError::LineBreakBetween),
        };
        assert_eq!(validate_same_line_without_semicolon(gap), same_line);
        assert_eq!(
            validate_semicolon_free_gap(gap),
            if semicolon {
                Err(GapValidationError::SemicolonBetween)
            } else {
                Ok(())
            },
        );
        assert_eq!(
            are_offsets_adjacent(left_end, right_start),
            trivia.is_empty()
        );
        assert_eq!(
            validate_adjacent_offsets(left_end, right_start),
            if trivia.is_empty() {
                Ok(())
            } else {
                Err(GapValidationError::NotAdjacent)
            },
        );
    }

    assert_eq!(
        validate_adjacent_offsets(41, 40),
        Err(GapValidationError::NotAdjacent)
    );
    assert_eq!(validate_adjacent_offsets(usize::MAX, usize::MAX), Ok(()));
}

// Copyright 2025 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Integration tests for the Earley parser driver (end-to-end).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod fixtures;
mod support;

#[cfg(feature = "events")]
use earley_parsing_core::event::StepKind;
use earley_parsing_core::forest::ParseCount;
use earley_parsing_core::test_util::Tok;
use earley_parsing_core::{ParseOptions, Parser};
use fixtures::{
    ambiguous_addition_grammar, arithmetic_expr, dyck_language, left_recursive_n_as,
    ll1_expr_grammar, ll1_expr_tokens, right_recursive_n_as, s_to_a_or_b, s_to_epsilon, s_to_nt_a,
    sequence_a_b, simple_parentheses, simple_s_to_a,
};
use support::init_tracing;

fn parse(
    g: std::sync::Arc<earley_parsing_core::grammar::Grammar<Tok>>,
    tokens: &[Tok],
) -> earley_parsing_core::ParseResult<Tok> {
    Parser::new(g).parse(tokens, ParseOptions::default())
}

#[test]
fn accepts_single_terminal() {
    init_tracing();
    let g = simple_s_to_a();
    let tokens = [Tok::A];
    let result = parse(g, &tokens);
    assert!(result.accepted, "Should accept 'A'");
}

#[test]
fn rejects_wrong_terminal() {
    init_tracing();
    let g = simple_s_to_a();
    let tokens = [Tok::B];
    let result = parse(g, &tokens);
    assert!(!result.accepted, "Should reject 'B'");
}

#[test]
fn accepts_sequence_ab() {
    init_tracing();
    let g = sequence_a_b();
    let tokens = [Tok::A, Tok::B];
    let result = parse(g, &tokens);
    assert!(result.accepted, "Should accept 'AB'");
}

#[test]
fn rejects_partial_sequence_a() {
    init_tracing();
    let g = sequence_a_b();
    let tokens = [Tok::A];
    let result = parse(g, &tokens);
    assert!(!result.accepted, "Should reject 'A' (incomplete)");
}

#[test]
fn rejects_wrong_order_ba() {
    init_tracing();
    let g = sequence_a_b();
    let tokens = [Tok::B, Tok::A];
    let result = parse(g, &tokens);
    assert!(!result.accepted, "Should reject 'BA' (wrong order)");
}

#[test]
fn accepts_via_nonterminal() {
    init_tracing();
    let g = s_to_nt_a();
    let tokens = [Tok::A];
    let result = parse(g, &tokens);
    assert!(result.accepted, "Should accept 'A' via nonterminal");
}

#[test]
fn accepts_empty_string() {
    init_tracing();
    let g = s_to_epsilon();
    let tokens: [Tok; 0] = [];
    let result = parse(g, &tokens);
    assert!(result.accepted, "Should accept empty string");
}

#[test]
fn accepts_alternative_a() {
    init_tracing();
    let g = s_to_a_or_b();
    for tok in [Tok::A, Tok::B] {
        let tokens = [tok];
        let result = parse(g.clone(), &tokens);
        assert!(result.accepted, "Should accept {tok:?} via alternative");
    }
}

/// Left-recursive grammar: S → S 'A' | 'A'. Ensures the parser terminates on
/// left recursion and accepts any non-empty sequence of `A` tokens.
#[test]
fn accepts_left_recursive_n_as() {
    init_tracing();
    let g = left_recursive_n_as();

    // Non-empty sequences of `A` should be accepted; empty should be rejected.
    for n in 1..=3 {
        let tokens = vec![Tok::A; n];
        let result = parse(g.clone(), &tokens);
        assert!(
            result.accepted,
            "Left-recursive grammar should accept {n} A's"
        );
    }

    // Empty input must be rejected.
    let tokens: [Tok; 0] = [];
    let result = parse(g, &tokens);
    assert!(!result.accepted, "Left-recursive grammar should reject ε");
}

/// Simple balanced-parentheses grammar: S → '(' S ')' | ε. This variant has no
/// concatenation and therefore a single unique parse tree for each balanced
/// string.
#[test]
fn recognizes_simple_parentheses_grammar() {
    init_tracing();
    let g = simple_parentheses();
    let cases = vec![
        (vec![], true),                         // ε
        (vec![Tok::LParen, Tok::RParen], true), // ()
        (
            vec![Tok::LParen, Tok::LParen, Tok::RParen, Tok::RParen],
            true,
        ), // (())
        (vec![Tok::LParen], false),             // "("
        (vec![Tok::RParen], false),             // ")"
    ];
    for (tokens, expected) in cases {
        let result = parse(g.clone(), &tokens);
        assert_eq!(
            result.accepted,
            expected,
            "Input {:?} should be {}",
            tokens,
            if expected { "accepted" } else { "rejected" }
        );
    }
}

/// Arithmetic expression grammar with precedence (E → E + T | T, T → T * F | F, F → (E) | id).
#[test]
fn recognizes_arithmetic_expression_cases() {
    init_tracing();
    let g = arithmetic_expr();

    let cases = vec![
        (vec![Tok::Id], true),
        (vec![Tok::Id, Tok::Star, Tok::Id], true),
        (vec![Tok::Id, Tok::Plus, Tok::Id, Tok::Star, Tok::Id], true),
        (
            vec![
                Tok::Id,
                Tok::Star,
                Tok::LParen,
                Tok::Id,
                Tok::Plus,
                Tok::Id,
                Tok::RParen,
            ],
            true,
        ),
        (vec![Tok::Id, Tok::Plus], false),
        (vec![Tok::Id, Tok::Star, Tok::Plus, Tok::Id], false),
        (vec![Tok::LParen, Tok::Id], false),
    ];

    for (tokens, expected) in cases {
        let result = parse(g.clone(), &tokens);
        assert_eq!(
            result.accepted,
            expected,
            "Arithmetic input {:?} should be {}",
            tokens,
            if expected { "accepted" } else { "rejected" }
        );
    }
}

/// Ambiguous addition grammar: S → S + S | id. Ensures parser accepts inputs
/// with multiple parses.
#[test]
fn recognizes_ambiguous_addition_grammar_cases() {
    init_tracing();
    let g = ambiguous_addition_grammar();

    let cases = vec![
        (vec![Tok::Id], true),
        (vec![Tok::Id, Tok::Plus, Tok::Id], true),
        (vec![Tok::Id, Tok::Plus, Tok::Id, Tok::Plus, Tok::Id], true),
        (vec![Tok::Plus], false),
        (vec![], false),
    ];

    for (tokens, expected) in cases {
        let result = parse(g.clone(), &tokens);
        assert_eq!(
            result.accepted,
            expected,
            "Ambiguous addition input {:?} should be {}",
            tokens,
            if expected { "accepted" } else { "rejected" }
        );
    }
}

#[test]
fn accepts_right_recursive_n_as() {
    init_tracing();
    let g = right_recursive_n_as();
    for n in 0..=3 {
        let tokens = vec![Tok::A; n];
        let result = parse(g.clone(), &tokens);
        assert!(result.accepted, "Should accept {n} A's");
    }
}

#[test]
fn recognizes_parentheses_grammar_cases() {
    init_tracing();
    let g = dyck_language();
    let test_cases = vec![
        (vec![], true),                         // ""
        (vec![Tok::LParen, Tok::RParen], true), // "()"
        (
            vec![Tok::LParen, Tok::LParen, Tok::RParen, Tok::RParen],
            true,
        ), // "(())"
        (vec![Tok::LParen], false),             // "(" - unbalanced
        (vec![Tok::RParen], false),             // ")" - unbalanced
    ];
    for (tokens, expected) in test_cases {
        let result = parse(g.clone(), &tokens);
        assert_eq!(
            result.accepted,
            expected,
            "Input {:?} should {}",
            tokens,
            if expected {
                "be accepted"
            } else {
                "be rejected"
            }
        );
    }
}

#[cfg(feature = "events")]
#[test]
fn test_event_capture() {
    init_tracing();
    let g = sequence_a_b();
    let tokens = [Tok::A, Tok::B];

    let options = ParseOptions::builder().capture_events(true).build();
    let result = Parser::new(g).parse(&tokens, options);

    assert!(result.accepted, "Should accept 'AB'");

    let events = result.events.expect("events should be captured");
    assert!(
        events.len() >= 4,
        "Should capture at least 4 events (Start + actions + Done), got {}",
        events.len()
    );
    assert_eq!(
        events.first().unwrap().kind,
        StepKind::Start,
        "First event should be Start"
    );
    assert_eq!(
        events.last().unwrap().kind,
        StepKind::Done,
        "Last event should be Done"
    );
}

#[test]
fn recognises_ll1_ambiguous_grammar() {
    init_tracing();

    let g = ll1_expr_grammar();
    let tokens = ll1_expr_tokens();

    let result = Parser::new(g).parse(&tokens, ParseOptions::default());

    // Assert recognition succeeds
    assert!(result.accepted, "Should accept '( n ) + n'");

    // Assert parse count is not zero
    assert_ne!(
        result.parse_count,
        Some(ParseCount::Zero),
        "Parse count should not be zero for accepted input"
    );
}

#[test]
fn parse_options_can_skip_forest_and_count() {
    let g = simple_s_to_a();
    let tokens = [Tok::A];
    let options = ParseOptions::builder()
        .return_forest(false)
        .compute_parse_count(false)
        .build();

    let result = Parser::new(g).parse(&tokens, options);

    assert!(result.accepted);
    assert!(result.forest.is_none());
    assert!(result.parse_count.is_none());
}

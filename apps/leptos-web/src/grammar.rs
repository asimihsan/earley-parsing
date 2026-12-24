// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use earley_parsing_core::grammar::{Grammar, GrammarBuilder, Symbol};
use earley_parsing_core::test_util::Tok;
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrammarChoice {
    Arithmetic,
    Parentheses,
    AmbiguousAddition,
    /// Ambiguous arithmetic with both addition and multiplication: E → E + E | E * E | id
    AmbiguousArithmetic,
}

impl GrammarChoice {
    pub fn grammar(&self) -> Arc<Grammar<Tok>> {
        let mut builder = match self {
            GrammarChoice::Arithmetic => GrammarBuilder::new("Expr"),
            GrammarChoice::Parentheses => GrammarBuilder::new("Parens"),
            GrammarChoice::AmbiguousAddition => GrammarBuilder::new("Expr"),
            GrammarChoice::AmbiguousArithmetic => GrammarBuilder::new("Expr"),
        }
        .unwrap_or_else(|error| panic!("failed to create GrammarBuilder: {error}"));

        match self {
            GrammarChoice::Arithmetic => {
                let expr = builder.start();
                let term = builder
                    .nt("Term")
                    .unwrap_or_else(|error| panic!("failed to create nonterminal Term: {error}"));
                let factor = builder
                    .nt("Factor")
                    .unwrap_or_else(|error| panic!("failed to create nonterminal Factor: {error}"));

                builder
                    .rule(expr)
                    .rhs([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(term)])
                    .alt([Symbol::N(term)]);

                builder
                    .rule(term)
                    .rhs([Symbol::N(term), Symbol::T(Tok::Times), Symbol::N(factor)])
                    .alt([Symbol::N(factor)]);

                builder
                    .rule(factor)
                    .rhs([
                        Symbol::T(Tok::LParen),
                        Symbol::N(expr),
                        Symbol::T(Tok::RParen),
                    ])
                    .alt([Symbol::T(Tok::Id)]);
            }
            GrammarChoice::Parentheses => {
                let parens = builder.start();
                builder
                    .rule(parens)
                    .rhs([
                        Symbol::T(Tok::LParen),
                        Symbol::N(parens),
                        Symbol::T(Tok::RParen),
                    ])
                    .alt([]);
            }
            GrammarChoice::AmbiguousAddition => {
                let expr = builder.start();
                builder
                    .rule(expr)
                    .rhs([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(expr)])
                    .alt([Symbol::T(Tok::Id)]);
            }
            GrammarChoice::AmbiguousArithmetic => {
                let expr = builder.start();
                builder
                    .rule(expr)
                    .rhs([Symbol::N(expr), Symbol::T(Tok::Plus), Symbol::N(expr)])
                    .alt([Symbol::N(expr), Symbol::T(Tok::Times), Symbol::N(expr)])
                    .alt([Symbol::T(Tok::Id)]);
            }
        }

        let grammar = builder
            .build()
            .unwrap_or_else(|error| panic!("grammar build failed: {error}"));
        Arc::new(grammar)
    }

    /// Get example input for this grammar choice
    pub fn example_input(&self) -> &'static str {
        match self {
            GrammarChoice::Arithmetic => "id + id * id",
            GrammarChoice::Parentheses => "( ( ) )",
            GrammarChoice::AmbiguousAddition => "id + id + id",
            GrammarChoice::AmbiguousArithmetic => "id + id * id",
        }
    }

    pub fn all_choices() -> Vec<Self> {
        vec![
            GrammarChoice::Arithmetic,
            GrammarChoice::Parentheses,
            GrammarChoice::AmbiguousAddition,
            GrammarChoice::AmbiguousArithmetic,
        ]
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "arithmetic" => GrammarChoice::Arithmetic,
            "parens" => GrammarChoice::Parentheses,
            "ambiguous" => GrammarChoice::AmbiguousAddition,
            "ambiguous-arith" => GrammarChoice::AmbiguousArithmetic,
            _ => GrammarChoice::Arithmetic,
        }
    }

    pub fn to_value(&self) -> &'static str {
        match self {
            GrammarChoice::Arithmetic => "arithmetic",
            GrammarChoice::Parentheses => "parens",
            GrammarChoice::AmbiguousAddition => "ambiguous",
            GrammarChoice::AmbiguousArithmetic => "ambiguous-arith",
        }
    }
}

impl fmt::Display for GrammarChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let display_name = match self {
            GrammarChoice::Arithmetic => "Arithmetic (id, +, *)",
            GrammarChoice::Parentheses => "Parentheses ()",
            GrammarChoice::AmbiguousAddition => "Ambiguous Addition (id, +)",
            GrammarChoice::AmbiguousArithmetic => "Ambiguous Arithmetic (id, +, *)",
        };
        write!(f, "{display_name}")
    }
}

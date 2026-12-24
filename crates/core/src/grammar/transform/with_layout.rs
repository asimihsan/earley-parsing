// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use crate::TokenKind;
use crate::grammar::{Grammar, NonTerm, NonTermMeta, Production, Symbol};
use crate::hasher::HashSet;
use thiserror::Error;

/// Options for [`inject_layout`].
///
/// This implements the **Track A** trivia strategy from the local-lexing plan:
/// trivia terminals remain real tokens, and the grammar is rewritten to consume
/// them explicitly via a `Layout` nonterminal.
///
/// In contrast, **Track B** uses `TriviaMode::Canonicalize` to skip trivia via
/// position canonicalization (`canon(k)`), which is faster and more ergonomic
/// but deliberately hides trivia from the grammar.
#[derive(Debug, Clone)]
pub struct LayoutTransformOptions {
    /// Name to use for the injected `Layout` nonterminal.
    ///
    /// If the input grammar has names, this must not collide with an existing
    /// nonterminal name.
    pub layout_name: String,

    /// If `true`, the transform introduces a fresh start symbol that wraps the
    /// original start with leading/trailing `Layout`.
    ///
    /// This is the ergonomics-preserving choice for most languages because it
    /// allows inputs like `" { } "` without requiring users to manually thread
    /// layout into the start productions.
    pub wrap_start: bool,
}

impl Default for LayoutTransformOptions {
    fn default() -> Self {
        Self {
            layout_name: "Layout".to_string(),
            wrap_start: true,
        }
    }
}

/// Errors produced by [`inject_layout`].
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LayoutTransformError {
    /// No trivia terminals were provided.
    #[error("layout transform requires at least one trivia terminal")]
    EmptyTriviaTerminals,

    /// The grammar has names and the requested `layout_name` is already taken.
    #[error("layout nonterminal name already exists in grammar: {name}")]
    LayoutNameAlreadyExists {
        /// Conflicting name.
        name: String,
    },

    /// The grammar has names and we could not find an unused wrapper start name.
    #[error("failed to allocate a unique wrapper start name (base {base})")]
    WrapperStartNameExhausted {
        /// Base name that was attempted.
        base: String,
    },
}

fn max_nonterm_index<T: TokenKind>(grammar: &Grammar<T>) -> usize {
    let mut max_idx = grammar.start.index();
    for prod in &grammar.productions {
        max_idx = max_idx.max(prod.lhs.index());
        for sym in &prod.rhs {
            if let Symbol::N(nt) = sym {
                max_idx = max_idx.max(nt.index());
            }
        }
    }
    max_idx
}

fn unique_name(existing: &[String], base: &str) -> Result<String, LayoutTransformError> {
    if !existing.iter().any(|s| s == base) {
        return Ok(base.to_string());
    }

    for i in 0..10_000 {
        let candidate = format!("{base}_{i}");
        if !existing.iter().any(|s| s == &candidate) {
            return Ok(candidate);
        }
    }

    Err(LayoutTransformError::WrapperStartNameExhausted {
        base: base.to_string(),
    })
}

/// Inject a `Layout` nonterminal between RHS symbols to make trivia grammar-visible.
///
/// Transform rules:
/// - For every production `A -> X Y Z`, produce `A -> X Layout Y Layout Z`.
/// - Productions with RHS length 0/1 are unchanged.
/// - A new `Layout` nonterminal is added as a nullable repetition over
///   `trivia_terminals`.
/// - By default, the start symbol is wrapped: `Start' -> Layout Start Layout`.
///
/// The injected `Layout` and wrapper start are marked as internal symbols so
/// CST extraction hides them by default.
///
/// # Errors
/// Returns [`LayoutTransformError`] if `trivia_terminals` is empty or if a
/// nonterminal name collision occurs.
pub fn inject_layout<T: TokenKind>(
    grammar: &Grammar<T>,
    trivia_terminals: &[T],
    options: LayoutTransformOptions,
) -> Result<Grammar<T>, LayoutTransformError> {
    if trivia_terminals.is_empty() {
        return Err(LayoutTransformError::EmptyTriviaTerminals);
    }

    let max_idx = max_nonterm_index(grammar);
    let required_len = (max_idx + 1)
        .max(grammar.names.len())
        .max(grammar.nonterm_meta.len());

    let layout_nt = NonTerm::new(required_len);
    let wrapper_start_nt = NonTerm::new(required_len + 1);

    let mut productions: Vec<Production<T>> = Vec::with_capacity(
        grammar.productions.len() + 1 + trivia_terminals.len() + usize::from(options.wrap_start),
    );

    // Rewrite original productions deterministically, preserving order.
    for prod in &grammar.productions {
        let rhs = &prod.rhs;
        if rhs.len() <= 1 {
            productions.push(prod.clone());
            continue;
        }

        let mut new_rhs: Vec<Symbol<T>> = Vec::with_capacity(rhs.len() * 2 - 1);
        for (i, sym) in rhs.iter().enumerate() {
            new_rhs.push(sym.clone());
            if i + 1 < rhs.len() {
                new_rhs.push(Symbol::N(layout_nt));
            }
        }

        productions.push(Production {
            lhs: prod.lhs,
            rhs: new_rhs,
        });
    }

    // Layout -> ε
    productions.push(Production {
        lhs: layout_nt,
        rhs: Vec::new(),
    });

    // Layout -> Trivia Layout (right-recursive, deterministic ordering).
    let mut seen: HashSet<T> = HashSet::default();
    for t in trivia_terminals {
        if !seen.insert(*t) {
            continue;
        }

        productions.push(Production {
            lhs: layout_nt,
            rhs: vec![Symbol::T(*t), Symbol::N(layout_nt)],
        });
    }

    // Optionally wrap the start: Start' -> Layout Start Layout
    let start = if options.wrap_start {
        productions.push(Production {
            lhs: wrapper_start_nt,
            rhs: vec![
                Symbol::N(layout_nt),
                Symbol::N(grammar.start),
                Symbol::N(layout_nt),
            ],
        });
        wrapper_start_nt
    } else {
        grammar.start
    };

    // Carry forward names/metadata, extending with internal entries for injected NTs.
    let mut names = grammar.names.clone();
    let mut meta = grammar.nonterm_meta.clone();
    if meta.len() < required_len {
        meta.resize(required_len, NonTermMeta::default());
    }

    // Mark injected nonterminals as internal.
    meta.push(NonTermMeta { is_internal: true });
    if options.wrap_start {
        meta.push(NonTermMeta { is_internal: true });
    }

    if names.len() == required_len {
        if names.iter().any(|n| n == &options.layout_name) {
            return Err(LayoutTransformError::LayoutNameAlreadyExists {
                name: options.layout_name,
            });
        }

        names.push(options.layout_name);

        if options.wrap_start {
            let wrapper_name = unique_name(&names, "$layout_wrap_start")?;
            names.push(wrapper_name);
        }
    }

    Ok(Grammar::with_names_and_meta(
        start,
        productions,
        names,
        meta,
    ))
}

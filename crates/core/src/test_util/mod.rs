// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Test utilities for the Earley parser.  This module purposely exposes a
//! very small public surface that is also available to integration
//! tests. Keeping these helpers public eliminates the need for every test
//! crate to re-define trivial token enums while not adding any test-only
//! dependencies to normal builds.

#![allow(clippy::too_long_first_doc_paragraph)]
// -------------------------------------------------------------------------
// Public helpers usable from *any* test (unit or integration)
// -------------------------------------------------------------------------

/// Tiny fixed token set used across parser tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Tok {
    /// Identifier placeholder.
    Id,
    /// Plus `+`
    Plus,
    /// Times `*`
    Times,
    /// Star `*`
    Star,
    /// Left parenthesis `(`
    LParen,
    /// Right parenthesis `)`
    RParen,
    /// Terminal `a` for tests.
    A,
    /// Terminal `b` for tests.
    B,
    /// Terminal `c` for tests.
    C,
    /// Terminal `d` for tests.
    D,
    /// Dot `.`
    Dot,
}

impl Tok {
    /// Returns the string representation (lexeme) of this token.
    #[must_use]
    pub const fn lexeme(&self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Plus => "+",
            Self::Times | Self::Star => "*",
            Self::LParen => "(",
            Self::RParen => ")",
            Self::A => "a",
            Self::B => "b",
            Self::C => "c",
            Self::D => "d",
            Self::Dot => ".",
        }
    }
}

impl std::fmt::Display for Tok {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.lexeme())
    }
}

/// Initialise a *very* simple `tracing` subscriber for unit tests.
///
/// This helper is deliberately unavailable to downstream integration tests:
/// those tests own their subscriber setup in `tests/support`, keeping the
/// production dependency graph free of `tracing-subscriber`.
#[cfg(test)]
#[allow(clippy::missing_panics_doc)]
pub fn init_tracing() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    if std::env::var_os("RUST_LOG").is_none() {
        return;
    }
    ONCE.call_once(|| {
        let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("trace"));
        let _ = tracing_subscriber::fmt()
            .without_time()
            .with_env_filter(env_filter)
            .with_test_writer()
            .try_init();
    });
}

// -------------------------------------------------------------------------
// proptest strategies – *only* compiled when running `cargo test`
// -------------------------------------------------------------------------

#[cfg(test)]
mod strategy;

#[cfg(test)]
pub use strategy::arb_small_grammar;

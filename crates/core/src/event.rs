#![allow(missing_docs)]
// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0
#![allow(unused_imports)]

//! Event types and change-tracking helpers for step-by-step visualisation.
//!
//! This module is **optional** at compile-time.  When the `events` cargo feature
//! is *disabled* the `Change` enum is replaced by a zero-sized placeholder and
//! the `Changes<T>` alias collapses to `()`.  Driver code can therefore keep a
//! single source path while paying *zero* runtime cost in release / CLI builds.
//!
//! ```toml
//! # In crates/core/Cargo.toml
//! [features]
//! default = []            # fast – no event tracking
//! events  = []            # enable Change diffs for WASM/teaching
//! ```
//!
//! The surrounding code should rely on the `push_change!` macro (defined in
//! `macros.rs`) to append changes.  When the feature is off the macro expands
//! to a no-op so all bookkeeping is erased by the optimiser.

use crate::TokenKind;
use crate::earley::item::Item;
use crate::earley::sppf::{PackedProd, SppfId};
use crate::grammar::Symbol;
use serde::{Deserialize, Serialize};

/// Pedagogical label – *why* did the driver produce this event?
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepKind {
    /// Synthetic seed action right after inserting the start item.
    Start,

    /// A **predict** added (NT → · RHS) items to the current column.
    Predict,

    /// A **scan** consumed one input token and advanced items to column *k+1*.
    Scan,

    /// A **complete** finished a non-terminal and advanced its waiting parents.
    Complete,

    /// Parsing finished – `accepted` indicates success.
    Done,
}

// ---------------------------------------------------------------------------
// Change enum – feature-gated
// ---------------------------------------------------------------------------

#[cfg(feature = "events")]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[non_exhaustive] // allow additive evolution
pub enum Change<Tok>
where
    Tok: TokenKind,
{
    // ------------------------------------------------------------------------
    //   Chart
    // ------------------------------------------------------------------------
    /// Insert `item` into column `col`.
    ChartInsert { col: usize, item: Item },

    /// Remove `item` from column `col` (rare - Leo or error recovery).
    ChartRemove { col: usize, item: Item },

    /// The *source* item that triggered this event (used for trace provenance).
    /// This is added exactly once per Event and always precedes the other
    /// changes so it can be easily identified.
    Trigger { col: usize, item: Item },
    // ------------------------------------------------------------------------

    // ------------------------------------------------------------------------
    //   SPPF
    // ------------------------------------------------------------------------
    /// A new symbol node `(sym, i, j)` was created.
    SppfSymbolNew {
        id: SppfId,
        sym: Symbol<Tok>,
        i: usize,
        j: usize,
    },

    /// A new packed derivation `prod` was attached to `parent`.
    SppfPackedNew { parent: SppfId, prod: PackedProd },
    // ------------------------------------------------------------------------
}

// ---------------------------------------------------------------------------
// Stub variant when events feature is OFF
// ---------------------------------------------------------------------------
#[cfg(not(feature = "events"))]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Change<Tok> {
    #[doc(hidden)]
    _Phantom(std::marker::PhantomData<Tok>),
}
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Type alias for the collection of changes
// ---------------------------------------------------------------------------
#[cfg(feature = "events")]
pub type Changes<Tok> = Vec<Change<Tok>>;

#[cfg(not(feature = "events"))]
pub type Changes<Tok> = std::marker::PhantomData<Tok>;
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Trigger provenance struct – feature-gated
// ---------------------------------------------------------------------------

#[cfg(feature = "events")]
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq, Hash)]
pub struct Trigger {
    /// Column in which the `item` was located.
    pub col: usize,
    /// The originating Earley item.
    pub item: Item,
    /// Optional free-form note (Leo, epsilon, etc.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[cfg(not(feature = "events"))]
#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq, Hash)]
pub struct Trigger(std::marker::PhantomData<()>);

// ---------------------------------------------------------------------------
// Triggers collection collapses to zero-cost when feature off
// ---------------------------------------------------------------------------

#[cfg(feature = "events")]
pub type Triggers = Vec<Trigger>;

#[cfg(not(feature = "events"))]
pub type Triggers = ();
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Event envelope returned by the driver/stepper
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event<Tok>
where
    Tok: TokenKind,
{
    /// Semantic label telling the UI *why* this happened.
    pub kind: StepKind,

    /// Ordered list of micro-diffs (or empty tuple when feature off).
    pub changes: Changes<Tok>,

    /// One or more items that triggered this event.
    #[serde(default)]
    pub triggers: Triggers,
}
// ---------------------------------------------------------------------------

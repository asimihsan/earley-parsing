// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Node types and structures for the SPPF.

use crate::grammar::Symbol;
use crate::{Span, TokenKind};
use serde::{Deserialize, Serialize};

/// Stable index into the [`Sppf`](super::Sppf) arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SppfId(pub(crate) usize);

/// Grammar slot `(prod,dot)` – labels an *intermediate* node.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SlotKey {
    /// Production id (index into `Grammar::productions`).
    pub prod: usize,

    /// Dot position *after* the recognised prefix.
    pub dot: usize,
}

/// Identifier of the production that generated a packed derivation.
///
/// Using an explicit enum avoids the need for *magic* sentinel values such as
/// `usize::MAX` and lets the compiler help ensure that terminal leaves are
/// handled in a type-safe manner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PackedProd {
    /// A *real* grammar production, referenced by its index in
    /// `Grammar::productions`.
    Normal(usize),

    /// Degenerate production representing a *terminal* leaf created by the
    /// scan step.  These leaves have no children but we still record a packed
    /// edge so that traversals can treat them uniformly with non-terminal
    /// derivations.
    TerminalLeaf,
}

/// **One packed derivation** under a symbol/intermediate node.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Packed {
    /// Production (or terminal leaf marker) that created this derivation.
    pub prod: PackedProd,

    /// Pivot position `k` that splits the parent span `[j,i)`.
    pub pivot: usize,

    /// Left child SPPF node – prefix recognised before the pivot.
    pub left: SppfId,

    /// Right child SPPF node – the symbol just completed at the pivot.
    pub right: SppfId,
}

/// Symbol node `(X,span)`.
///
/// **Invariant**: The span must be properly ordered (enforced by `Span::new`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SymbolNode<T: TokenKind> {
    /// Symbol being recognised.
    pub sym: Symbol<T>,

    /// Span `[start, end)` in the input.
    pub span: Span,

    /// Packed derivations.
    pub family: Vec<Packed>,
}

/// Intermediate node `(slot,span)` that binarises long RHS prefixes.
///
/// **Invariant**: The span must be properly ordered (enforced by `Span::new`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IntermediateNode {
    /// Grammar slot `(prod,dot)`.
    pub slot: SlotKey,

    /// Span `[start, end)` in the input.
    pub span: Span,

    /// Packed derivations.
    pub family: Vec<Packed>,
}

/// Node stored in the arena – either a symbol or an intermediate.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Node<T: TokenKind> {
    /// Symbol node `(X,span)`.
    Symbol(SymbolNode<T>),

    /// Intermediate node `(slot,span)`.
    Intermediate(IntermediateNode),
}

// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

//! Mermaid visualization for the **packed SPPF DAG** (not just one extracted tree).
//!
//! This renders the packed forest itself:
//! - shared substructure is visible,
//! - packed alternatives are explicit,
//! - ambiguity is represented without enumerating trees.
//!
//! Output is deterministic: nodes and packed families are emitted in stable orders.

mod graph;
mod labels;

use super::Sppf;
use super::node::SppfId;
use crate::TokenKind;
use crate::grammar::Grammar;

/// Hard limits for visualization output.
///
/// The packed DAG can be much larger than any individual parse tree, especially under lexical
/// ambiguity or highly ambiguous grammars. These limits prevent accidentally producing an enormous
/// Mermaid diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VizLimit {
    /// Maximum number of Mermaid nodes emitted (SPPF nodes + packed nodes + truncation marker).
    pub max_nodes: usize,
    /// Maximum number of Mermaid edges emitted (including the truncation marker edge).
    pub max_edges: usize,
}

impl Default for VizLimit {
    fn default() -> Self {
        Self {
            // Big enough for our existing examples/tests, small enough to avoid "paste a novel" output.
            max_nodes: 400,
            max_edges: 1200,
        }
    }
}

/// Label verbosity settings for packed SPPF diagrams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PackedSppfLabelStyle {
    /// Compact labels optimised for large diagrams.
    Compact,
    /// More verbose labels suitable for docs and debugging.
    #[default]
    Verbose,
}

/// Options for rendering packed SPPF Mermaid diagrams.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PackedSppfVizOpts {
    /// Output size limits.
    pub limit: VizLimit,
    /// Label verbosity.
    pub label_style: PackedSppfLabelStyle,
}

impl<T: TokenKind> Sppf<T> {
    /// Render the packed SPPF DAG rooted at `root` as a Mermaid flowchart (`graph TD`).
    #[must_use]
    pub fn to_packed_mermaid(&self, root: SppfId, grammar: &Grammar<T>) -> String {
        self.to_packed_mermaid_opts(root, grammar, PackedSppfVizOpts::default())
    }

    /// Render the packed SPPF DAG as Mermaid with custom visualization options.
    #[must_use]
    pub fn to_packed_mermaid_opts(
        &self,
        root: SppfId,
        grammar: &Grammar<T>,
        opts: PackedSppfVizOpts,
    ) -> String {
        graph::to_packed_mermaid(self, root, grammar, opts)
    }
}

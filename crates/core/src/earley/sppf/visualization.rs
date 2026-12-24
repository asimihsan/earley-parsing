// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Visualization functionality for parse trees.

use super::node::{IntermediateNode, Node, Packed, PackedProd, SppfId, SymbolNode};
use super::traversal::ParseTree;
use crate::grammar::{Grammar, NonTerm, Symbol};
use crate::{Span, TokenKind};
use std::fmt::Write;

/// Options for controlling visualization output.
#[derive(Clone, Copy, Debug)]
pub struct VizOpts {
    /// Whether to show intermediate nodes from binarization.
    pub show_intermediates: bool,
    /// Whether to show epsilon (empty) productions.
    pub show_epsilons: bool,
}

impl Default for VizOpts {
    fn default() -> Self {
        Self {
            show_intermediates: false, // Hide by default for cleaner output
            show_epsilons: true,       // Show by default for completeness
        }
    }
}

/// A concrete tree node extracted from the SPPF.
#[derive(Debug, Clone)]
pub enum TreeNode<T: TokenKind> {
    /// Terminal node
    Terminal {
        /// Terminal symbol
        symbol: T,
        /// Span in the input
        span: Span,
    },
    /// Epsilon node (empty string)
    Epsilon {
        /// Span in the input
        span: Span,
    },
    /// Non-terminal node
    NonTerminal {
        /// Non-terminal symbol
        symbol: NonTerm,
        /// Production used
        production: usize,
        /// Span in the input
        span: Span,
        /// Child nodes
        children: Vec<Self>,
    },
    /// Intermediate node (for binarized productions)
    Intermediate {
        /// Production and dot position
        production: usize,
        /// Dot position in the production
        dot: usize,
        /// Span in the input
        span: Span,
        /// Child nodes (always 2 for binary)
        children: Vec<Self>,
    },
}

impl<T: TokenKind> TreeNode<T> {
    /// Get the span of this node.
    pub const fn span(&self) -> Span {
        match self {
            Self::Terminal { span, .. }
            | Self::Epsilon { span }
            | Self::NonTerminal { span, .. }
            | Self::Intermediate { span, .. } => *span,
        }
    }
}

impl<T: TokenKind> ParseTree<'_, T> {
    /// Extract a concrete tree structure from this parse tree.
    ///
    /// This follows the SPPF using the recorded choices to build one specific derivation.
    #[must_use]
    pub fn to_tree(&self) -> TreeNode<T> {
        self.to_tree_opts(VizOpts::default())
    }

    /// Extract a concrete tree structure with custom visualization options.
    #[must_use]
    pub fn to_tree_opts(&self, opts: VizOpts) -> TreeNode<T> {
        let mut visited = crate::hasher::HashSet::default();
        self.extract_tree_node(self.root, &mut visited, opts)
    }

    /// Lookup the chosen packed alternative index for a given node, falling back to 0 when the
    /// node has no explicit entry in the `choices` list.
    #[inline]
    fn choice(&self, id: SppfId) -> usize {
        self.choices
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .map_or(0, |(_, alt)| *alt)
    }

    /// Recursively extract a tree node from the SPPF.
    fn extract_tree_node(
        &self,
        id: SppfId,
        visited: &mut crate::hasher::HashSet<SppfId>,
        opts: VizOpts,
    ) -> TreeNode<T> {
        // Check for cycles
        if visited.contains(&id) {
            // Return a placeholder for cycles to avoid infinite recursion
            // This represents a cycle in the SPPF structure
            return TreeNode::NonTerminal {
                symbol: NonTerm::new(usize::MAX), // Special marker for cycles
                production: usize::MAX,
                span: Span::new(0, 1), // Use valid span for cycle marker
                children: vec![],
            };
        }
        visited.insert(id);

        let node = &self.sppf.arena[id.0];

        let result = match node {
            Node::Symbol(sym_node) => self.extract_symbol_node(id, sym_node, visited, opts),
            Node::Intermediate(inter_node) => {
                self.extract_intermediate_node(id, inter_node, visited, opts)
            }
        };

        visited.remove(&id);
        result
    }

    /// Extract a symbol node from the SPPF.
    fn extract_symbol_node(
        &self,
        id: SppfId,
        sym_node: &SymbolNode<T>,
        visited: &mut crate::hasher::HashSet<SppfId>,
        opts: VizOpts,
    ) -> TreeNode<T> {
        match sym_node.sym {
            Symbol::T(ref terminal) => TreeNode::Terminal {
                symbol: *terminal,
                span: sym_node.span,
            },
            Symbol::N(nonterminal) => {
                if sym_node.family.is_empty() {
                    // This is an epsilon production
                    if opts.show_epsilons {
                        TreeNode::Epsilon {
                            span: sym_node.span,
                        }
                    } else {
                        // Return empty non-terminal for hidden epsilons
                        TreeNode::NonTerminal {
                            symbol: nonterminal,
                            production: 0, // Default production for epsilon
                            span: sym_node.span,
                            children: vec![],
                        }
                    }
                } else {
                    // Get the selected alternative for this node
                    let alt_idx = self
                        .choices
                        .iter()
                        .find(|(node_id, _)| *node_id == id)
                        .map_or(0, |(_, alt)| *alt);

                    let packed = &sym_node.family[alt_idx.min(sym_node.family.len() - 1)];

                    match packed.prod {
                        PackedProd::Normal(prod_idx) => {
                            let children = self.extract_packed_children(packed, visited, opts);
                            TreeNode::NonTerminal {
                                symbol: nonterminal,
                                production: prod_idx,
                                span: sym_node.span,
                                children,
                            }
                        }
                        PackedProd::TerminalLeaf => {
                            unreachable!("TerminalLeaf encountered on non-terminal symbol node")
                        }
                    }
                }
            }
        }
    }

    /// Extract an intermediate node from the SPPF.
    fn extract_intermediate_node(
        &self,
        id: SppfId,
        inter_node: &IntermediateNode,
        visited: &mut crate::hasher::HashSet<SppfId>,
        opts: VizOpts,
    ) -> TreeNode<T> {
        // Even when `show_intermediates=false`, we keep the intermediate node in the
        // extracted tree so callers can deterministically flatten it away.
        //
        // Critically, we must *never* render an intermediate as a normal non-terminal
        // production: intermediate spans may cover an incomplete RHS prefix (e.g. `S +`),
        // and mislabeling them as `S -> S + S` is misleading.
        let alt_idx = self.choice(id);
        let packed = &inter_node.family[alt_idx.min(inter_node.family.len() - 1)];
        let children = self.extract_packed_children(packed, visited, opts);

        TreeNode::Intermediate {
            production: inter_node.slot.prod,
            dot: inter_node.slot.dot,
            span: inter_node.span,
            children,
        }
    }

    /// Extract children from a packed node.
    fn extract_packed_children(
        &self,
        packed: &Packed,
        visited: &mut crate::hasher::HashSet<SppfId>,
        opts: VizOpts,
    ) -> Vec<TreeNode<T>> {
        // Skip synthetic terminal‐leaf families – they carry no additional information.
        if matches!(packed.prod, PackedProd::TerminalLeaf) {
            return vec![];
        }

        // Self-loop packed nodes (left == right) represent unary derivations (ε or similar).
        if packed.left == packed.right {
            return vec![self.extract_tree_node(packed.left, visited, opts)];
        }

        let mut out = Vec::new();
        for child_id in [packed.left, packed.right] {
            let child_node = self.extract_tree_node(child_id, visited, opts);

            if opts.show_intermediates {
                out.push(child_node);
            } else {
                match child_node {
                    // When intermediates are hidden, splice them away entirely so the resulting
                    // tree reflects *real* grammar productions and spans.
                    TreeNode::Intermediate { children, .. } => out.extend(children),
                    // If we are hiding intermediates and encounter a dummy NonTerminal with a
                    // single child, splice it away to keep the CST shallow.
                    TreeNode::NonTerminal { children, .. } if children.len() == 1 => {
                        out.extend(children);
                    }
                    other => out.push(other),
                }
            }
        }

        out
    }

    /// Generate a Mermaid diagram for this parse tree.
    ///
    /// The diagram shows the hierarchical structure with production rules and spans.
    #[must_use]
    pub fn to_mermaid(&self, grammar: &Grammar<T>) -> String {
        self.to_mermaid_opts(grammar, VizOpts::default())
    }

    /// Generate a Mermaid diagram with custom visualization options.
    #[must_use]
    pub fn to_mermaid_opts(&self, grammar: &Grammar<T>, opts: VizOpts) -> String {
        let tree = self.to_tree_opts(opts);
        let mut output = String::new();
        let _ = writeln!(
            output,
            r"---
config:
  layout: elk
  elk:
    mergeEdges: true
    nodePlacementStrategy: BRANDES_KOEPF
---
graph TD"
        );

        let mut node_counter = 0;
        tree_to_mermaid_rec(&tree, grammar, &mut output, &mut node_counter, "root");

        output
    }
}

/// Recursively generate Mermaid nodes.
fn tree_to_mermaid_rec<T: TokenKind>(
    node: &TreeNode<T>,
    grammar: &Grammar<T>,
    output: &mut String,
    counter: &mut usize,
    node_id: &str,
) {
    match node {
        TreeNode::Terminal { symbol, span } => {
            let _ = writeln!(output, r#"    {node_id}["{symbol:?}{span}"]"#);
        }
        TreeNode::Epsilon { span } => {
            let _ = writeln!(output, r#"    {node_id}["ε{span}"]"#);
        }
        TreeNode::NonTerminal {
            symbol,
            production,
            span,
            children,
        } => {
            // Handle cycle marker specially
            if *production == usize::MAX {
                let _ = writeln!(output, r#"    {node_id}["CYCLE<br/>{span}"]"#);
            } else {
                // Use pretty grammar labels
                let prod = &grammar.productions[*production];
                let lhs = grammar.pretty_nt(*symbol);
                let rhs = prod
                    .rhs
                    .iter()
                    .map(|s| grammar.pretty_sym(s))
                    .collect::<Vec<_>>()
                    .join(" ");

                let _ = writeln!(output, r#"    {node_id}["{lhs} -> {rhs}<br/>{span}"]"#);
            }

            // Add children
            for child in children {
                *counter += 1;
                let child_id = format!("n{counter}");
                let _ = writeln!(output, r"    {node_id} --> {child_id}");
                tree_to_mermaid_rec(child, grammar, output, counter, &child_id);
            }
        }
        TreeNode::Intermediate {
            production,
            dot,
            span,
            children,
        } => {
            // Format intermediate node with pretty labels
            let prod = &grammar.productions[*production];
            let lhs = grammar.pretty_nt(prod.lhs);
            let mut rhs_parts = Vec::new();
            for (i, sym) in prod.rhs.iter().enumerate() {
                if i == *dot {
                    rhs_parts.push("•".to_string());
                }
                rhs_parts.push(grammar.pretty_sym(sym));
            }
            if *dot == prod.rhs.len() {
                rhs_parts.push("•".to_string());
            }
            let rhs = rhs_parts.join(" ");

            let _ = writeln!(output, r#"    {node_id}["{lhs} -> {rhs}<br/>{span}"]"#);

            // Add children
            for child in children {
                *counter += 1;
                let child_id = format!("n{counter}");
                let _ = writeln!(output, r"    {node_id} --> {child_id}");
                tree_to_mermaid_rec(child, grammar, output, counter, &child_id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::earley::sppf::Sppf;
    use crate::test_util::Tok;

    #[test]
    fn test_tree_extraction() {
        // This is a basic smoke test for tree extraction
        // More comprehensive tests are in the integration tests
        let mut sppf = Sppf::new();
        let root = sppf.symbol(Symbol::T(Tok::Id), Span::new(0, 1));

        // Create a basic parse tree for testing
        let choices = vec![];
        let tree = ParseTree {
            sppf: &sppf,
            root,
            choices,
        };
        let extracted = tree.to_tree();

        // Should extract a terminal node
        matches!(extracted, TreeNode::Terminal { .. });
    }
}

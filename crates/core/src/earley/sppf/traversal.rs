// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Traversal functionality for enumerating parse trees from the SPPF.

use super::Sppf;
use super::node::{Node, PackedProd, SppfId};
use crate::TokenKind;
use serde::Serialize;
use std::collections::VecDeque;
use tracing::trace;

/// **Depth-first iterator** over all parse trees rooted at a given SPPF node.
///
///  • Automatically enumerates every combination of packed alternatives.
///  • Allocates *O(a)* memory where *a* is the number of ambiguous nodes
///    visited so far by the iterator.
#[derive(Debug, Clone)]
pub struct Traversal<'a, T: TokenKind> {
    pub(super) sppf: &'a Sppf<T>,
    pub(super) root_id: SppfId,
    /// Queue of yet-to-visit choice vectors (breadth-first enumeration).
    pub(super) queue: VecDeque<Vec<(SppfId, usize)>>,
}

/// **Immutable view** of a single parse tree chosen from the SPPF.
#[derive(Debug, Clone, Serialize)]
pub struct ParseTree<'a, T: TokenKind> {
    pub(crate) sppf: &'a Sppf<T>,
    pub(crate) root: SppfId,
    // Stores (node id, chosen alt idx) for ambiguous nodes.
    pub(crate) choices: Vec<(SppfId, usize)>,
}

impl<T: TokenKind> ParseTree<'_, T> {
    /// Return the SPPF node id that forms the root of this parse tree.
    #[must_use]
    pub const fn root_id(&self) -> SppfId {
        self.root
    }
}

impl<'a, T: TokenKind> Traversal<'a, T> {
    /// Create a new traversal iterator starting at `root`.
    #[must_use]
    pub fn new(sppf: &'a Sppf<T>, root: SppfId) -> Self {
        // Build initial choice vector using the *first* packed alternative at
        // every ambiguous node encountered in a DFS walk.
        let mut initial_path: Vec<(SppfId, usize)> = Vec::new();

        // Iterative DFS to avoid stack overflow
        let mut visited = crate::hasher::HashSet::default();
        let mut stack = VecDeque::new();
        stack.push_back(root);

        while let Some(id) = stack.pop_back() {
            trace!(
                "dfs: id={:?}, visited={:?}, choices={:?}",
                id, visited, initial_path
            );

            if !visited.insert(id) {
                trace!("dfs: id={:?} already visited", id);
                continue; // already visited – avoid infinite cycles
            }

            let family = match &sppf.arena[id.0] {
                Node::Symbol(sym) => {
                    trace!("dfs: id={:?} is symbol", id);
                    &sym.family
                }
                Node::Intermediate(inter) => {
                    trace!("dfs: id={:?} is intermediate", id);
                    &inter.family
                }
            };

            if family.is_empty() {
                trace!("dfs: id={:?} has no family", id);
                continue;
            }

            // If ambiguous, record that we chose alt 0.
            if family.len() > 1 {
                trace!("dfs: id={:?} is ambiguous", id);
                initial_path.push((id, 0));
            }

            // Push children of alt 0 onto stack (in reverse order for proper DFS order).
            let kid0 = &family[0];
            trace!("dfs: id={:?} choosing alt 0", id);
            // Skip children for terminal leaves to avoid self-loops
            if !matches!(kid0.prod, PackedProd::TerminalLeaf) {
                stack.push_back(kid0.right);
                stack.push_back(kid0.left);
            }
        }

        let mut queue = VecDeque::new();
        queue.push_back(initial_path);

        Self {
            sppf,
            root_id: root,
            queue,
        }
    }

    /// Return the root node id associated with a particular choice vector.
    pub(super) const fn path_root_id(&self, choices: &[(SppfId, usize)]) -> SppfId {
        let _ = choices;
        self.root_id
    }
}

impl<'a, T: TokenKind> Iterator for Traversal<'a, T> {
    type Item = ParseTree<'a, T>;

    fn next(&mut self) -> Option<Self::Item> {
        // Pop current choice vector.
        let current = self.queue.pop_front()?;

        // Create ParseTree to return.
        let tree = ParseTree {
            sppf: self.sppf,
            root: self.path_root_id(&current),
            choices: current.clone(),
        };

        // Generate *one* new choice vector by incrementing the right-most
        // ambiguous node whose alternative can be advanced.
        let mut next_choices_opt: Option<Vec<(SppfId, usize)>> = None;

        'search: {
            let mut new_vec = current;
            for idx in (0..new_vec.len()).rev() {
                let (node_id, alt_idx) = new_vec[idx];
                let family_len = match &self.sppf.arena[node_id.0] {
                    Node::Symbol(sym) => sym.family.len(),
                    Node::Intermediate(inter) => inter.family.len(),
                };
                if alt_idx + 1 < family_len {
                    // Bump this alternative
                    new_vec[idx].1 += 1;
                    // Reset all deeper choices by trimming the vector.
                    new_vec.truncate(idx + 1);

                    // Recompute first choices for subtree rooted at the child
                    // reached via the *new* alternative.
                    let packed = match &self.sppf.arena[node_id.0] {
                        Node::Symbol(sym) => &sym.family[new_vec[idx].1],
                        Node::Intermediate(inter) => &inter.family[new_vec[idx].1],
                    };

                    // Helper to append first-choice path iteratively.
                    let mut vis = crate::hasher::HashSet::default();
                    let mut stack = VecDeque::new();
                    stack.push_back(packed.left);
                    stack.push_back(packed.right);

                    while let Some(id) = stack.pop_back() {
                        if !vis.insert(id) {
                            continue;
                        }
                        let family = match &self.sppf.arena[id.0] {
                            Node::Symbol(sym) => &sym.family,
                            Node::Intermediate(inter) => &inter.family,
                        };
                        if family.is_empty() {
                            continue;
                        }
                        if family.len() > 1 {
                            new_vec.push((id, 0));
                        }
                        // Skip children for terminal leaves
                        if !matches!(family[0].prod, PackedProd::TerminalLeaf) {
                            stack.push_back(family[0].right);
                            stack.push_back(family[0].left);
                        }
                    }

                    next_choices_opt = Some(new_vec);
                    break 'search;
                }
            }
        }

        if let Some(vec) = next_choices_opt {
            self.queue.push_back(vec);
        }

        Some(tree)
    }
}

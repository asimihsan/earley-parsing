// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Debug formatting implementation for the SPPF.

use super::Sppf;
use super::node::{Node, SppfId};
use crate::TokenKind;
use std::fmt;

impl<T: TokenKind> fmt::Debug for Sppf<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Find root nodes (nodes that appear in sym_memo with j=0)
        let mut roots: Vec<SppfId> = self
            .sym_memo
            .iter()
            .filter_map(|((_, span), &id)| if span.start() == 0 { Some(id) } else { None })
            .collect();
        roots.sort_by_key(|id| id.0);

        // Header line with summary
        writeln!(
            f,
            "Sppf {{ nodes = {}, roots = {:?}, sym_memo = {}, slot_memo = {} }}",
            self.arena.len(),
            roots,
            self.sym_memo.len(),
            self.slot_memo.len()
        )?;

        // Arena listing - limit to first 100 nodes unless in alternate mode
        let limit = if f.alternate() {
            self.arena.len()
        } else {
            100.min(self.arena.len())
        };
        let root_set: crate::hasher::HashSet<SppfId> = roots.into_iter().collect();

        for (idx, node) in self.arena.iter().enumerate().take(limit) {
            let id = SppfId(idx);
            let is_root = root_set.contains(&id);
            let root_marker = if is_root { "   ← root" } else { "" };

            match node {
                Node::Symbol(sym) => {
                    writeln!(
                        f,
                        "  {:2}: Sym  {:?}  {} fam={}{}",
                        idx,
                        sym.sym,
                        sym.span,
                        sym.family.len(),
                        root_marker
                    )?;

                    // Show family details in alternate mode
                    if f.alternate() && !sym.family.is_empty() {
                        let mut sorted_family = sym.family.clone();
                        sorted_family.sort_unstable();
                        for packed in &sorted_family {
                            writeln!(
                                f,
                                "      - Packed {{ prod = {:?}, pivot = {}, kids = ({},{}) }}",
                                packed.prod, packed.pivot, packed.left.0, packed.right.0
                            )?;
                        }
                    }
                }
                Node::Intermediate(inter) => {
                    writeln!(
                        f,
                        "  {:2}: Int  ({}•{})  {} fam={}{}",
                        idx,
                        inter.slot.prod,
                        inter.slot.dot,
                        inter.span,
                        inter.family.len(),
                        root_marker
                    )?;

                    // Show family details in alternate mode
                    if f.alternate() && !inter.family.is_empty() {
                        let mut sorted_family = inter.family.clone();
                        sorted_family.sort_unstable();
                        for packed in &sorted_family {
                            writeln!(
                                f,
                                "      - Packed {{ prod = {:?}, pivot = {}, kids = ({},{}) }}",
                                packed.prod, packed.pivot, packed.left.0, packed.right.0
                            )?;
                        }
                    }
                }
            }
        }

        // Show truncation notice if we limited output
        if limit < self.arena.len() {
            writeln!(f, "  ... ({} more nodes)", self.arena.len() - limit)?;
        }

        Ok(())
    }
}

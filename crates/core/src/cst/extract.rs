// Copyright 2025 Asim Ihsan
//
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0.
// If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

use super::TerminalSource;
use super::{CstError, CstNode, CstOptions};
use crate::Span;
use crate::TokenKind;
use crate::earley::sppf::{Node, PackedProd, SppfId};
use crate::forest::ParseTree;
use crate::grammar::{Grammar, NonTerm, Symbol};
use crate::hasher;

impl<T: TokenKind> ParseTree<'_, T> {
    /// Extract a CST from this chosen parse tree.
    ///
    /// # Errors
    /// Returns a [`CstError`] if the chosen derivation cannot be materialized as a CST.
    /// This includes cycle detection, invalid terminal spans, or missing epsilon
    /// productions.
    pub fn to_cst<Src>(
        &self,
        grammar: &Grammar<T>,
        source: &Src,
        options: CstOptions,
    ) -> Result<CstNode<T>, CstError>
    where
        Src: TerminalSource<T> + ?Sized,
    {
        let mut visited = hasher::HashSet::default();
        let mut out = self.extract_nodes(self.root, grammar, source, options, &mut visited)?;

        match out.len() {
            1 => Ok(out.swap_remove(0)),
            0 => Err(CstError::NoParseTree),
            _ => {
                // Root is expected to be a symbol node. If this happens, the forest is malformed.
                Err(CstError::NoParseTree)
            }
        }
    }

    #[inline]
    fn chosen_alt(&self, id: SppfId) -> usize {
        self.choices
            .iter()
            .find(|(node_id, _)| *node_id == id)
            .map_or(0, |(_, alt)| *alt)
    }

    fn extract_nodes<Src>(
        &self,
        id: SppfId,
        grammar: &Grammar<T>,
        source: &Src,
        options: CstOptions,
        visited: &mut hasher::HashSet<SppfId>,
    ) -> Result<Vec<CstNode<T>>, CstError>
    where
        Src: TerminalSource<T> + ?Sized,
    {
        if !visited.insert(id) {
            return Err(CstError::CycleDetected { id });
        }

        let node = &self.sppf.arena[id.0];
        let result = match node {
            Node::Symbol(sym_node) => match &sym_node.sym {
                Symbol::T(kind) => {
                    let input_span = sym_node.span;
                    let source_span = source.span_source_span(input_span)?;
                    let lexeme = source.terminal_lexeme(kind, input_span)?;

                    vec![CstNode::Terminal {
                        kind: *kind,
                        input_span,
                        source_span,
                        lexeme,
                    }]
                }
                Symbol::N(nonterminal) => {
                    let input_span = sym_node.span;
                    let source_span = source.span_source_span(input_span)?;
                    let is_internal = grammar.is_internal(*nonterminal);

                    if sym_node.family.is_empty() {
                        let production = epsilon_production_index(grammar, *nonterminal)?;
                        let mut children = Vec::new();
                        if options.include_epsilons {
                            children.push(CstNode::Epsilon {
                                input_span,
                                source_span: source.span_source_span(input_span)?,
                            });
                        }

                        if is_internal && !options.include_internal {
                            make_hidden_node(input_span, source_span, children)
                        } else {
                            vec![CstNode::NonTerminal {
                                symbol: *nonterminal,
                                production,
                                input_span,
                                source_span,
                                children,
                            }]
                        }
                    } else {
                        let alt_idx = self.chosen_alt(id);
                        let packed = sym_node
                            .family
                            .get(alt_idx)
                            .unwrap_or_else(|| &sym_node.family[sym_node.family.len() - 1]);

                        let production = match packed.prod {
                            PackedProd::Normal(idx) => idx,
                            PackedProd::TerminalLeaf => {
                                return Err(CstError::UnexpectedTerminalLeaf { id });
                            }
                        };

                        let children = self.extract_cst_packed_children(
                            packed, grammar, source, options, visited,
                        )?;
                        // The node's source span is the cover of the text its
                        // terminals occupy. The Earley span ends where the next
                        // token begins, so in text mode it would carry the
                        // trailing trivia (`A ` for the place `A`), and a
                        // consumer anchoring a diagnostic on it would underline
                        // the space after the name.
                        let source_span = terminal_cover(&children).or(source_span);

                        if is_internal && !options.include_internal {
                            make_hidden_node(input_span, source_span, children)
                        } else {
                            vec![CstNode::NonTerminal {
                                symbol: *nonterminal,
                                production,
                                input_span,
                                source_span,
                                children,
                            }]
                        }
                    }
                }
            },
            Node::Intermediate(inter_node) => {
                if inter_node.family.is_empty() {
                    return Err(CstError::MissingPackedFamily { id });
                }

                let alt_idx = self.chosen_alt(id);
                let packed = inter_node
                    .family
                    .get(alt_idx)
                    .unwrap_or_else(|| &inter_node.family[inter_node.family.len() - 1]);

                self.extract_cst_packed_children(packed, grammar, source, options, visited)?
            }
        };

        visited.remove(&id);
        Ok(result)
    }

    fn extract_cst_packed_children<Src>(
        &self,
        packed: &crate::earley::sppf::Packed,
        grammar: &Grammar<T>,
        source: &Src,
        options: CstOptions,
        visited: &mut hasher::HashSet<SppfId>,
    ) -> Result<Vec<CstNode<T>>, CstError>
    where
        Src: TerminalSource<T> + ?Sized,
    {
        if matches!(packed.prod, PackedProd::TerminalLeaf) {
            return Ok(Vec::new());
        }

        if packed.left == packed.right {
            return self.extract_nodes(packed.left, grammar, source, options, visited);
        }

        let mut out = Vec::new();
        out.extend(self.extract_nodes(packed.left, grammar, source, options, visited)?);
        out.extend(self.extract_nodes(packed.right, grammar, source, options, visited)?);
        Ok(out)
    }
}

/// The smallest span covering every source span among `children`, or `None`
/// when no child carries one (an all-epsilon derivation, or a source that
/// maps no spans).
fn terminal_cover<T: TokenKind>(children: &[CstNode<T>]) -> Option<Span> {
    children
        .iter()
        .filter_map(|child| match child {
            CstNode::Terminal { source_span, .. }
            | CstNode::Epsilon { source_span, .. }
            | CstNode::NonTerminal { source_span, .. }
            | CstNode::Hidden { source_span, .. } => *source_span,
        })
        .reduce(|a, b| Span::new(a.start().min(b.start()), a.end().max(b.end())))
}

fn make_hidden_node<T: TokenKind>(
    input_span: Span,
    source_span: Option<Span>,
    children: Vec<CstNode<T>>,
) -> Vec<CstNode<T>> {
    if children.is_empty() {
        return Vec::new();
    }

    let mut flattened = Vec::with_capacity(children.len());
    for child in children {
        match child {
            CstNode::Hidden { children, .. } => flattened.extend(children),
            other => flattened.push(other),
        }
    }

    vec![CstNode::Hidden {
        input_span,
        source_span,
        children: flattened,
    }]
}

fn epsilon_production_index<T: TokenKind>(
    grammar: &Grammar<T>,
    symbol: NonTerm,
) -> Result<usize, CstError> {
    let prod_ids = grammar.prod_ids_of(symbol).unwrap_or_default();
    for &idx in prod_ids {
        if grammar.productions[idx].rhs.is_empty() {
            return Ok(idx);
        }
    }
    Err(CstError::MissingEpsilonProduction { symbol })
}

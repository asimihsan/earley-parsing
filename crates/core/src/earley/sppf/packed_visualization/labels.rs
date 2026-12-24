// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::PackedSppfLabelStyle;
use crate::TokenKind;
use crate::earley::sppf::node::{Node, Packed, PackedProd};
use crate::grammar::{Grammar, Symbol};

pub(super) fn sppf_node_label<T: TokenKind>(
    node: &Node<T>,
    grammar: &Grammar<T>,
    label_style: PackedSppfLabelStyle,
) -> String {
    match node {
        Node::Symbol(sym) => match sym.sym {
            // Prefix terminals so they don't visually collide with non-terminals that share a name
            // (e.g. token kind `A` and non-terminal `A` in the same grammar).
            Symbol::T(ref terminal) => format!("T({terminal:?}){}", sym.span),
            Symbol::N(nonterminal) => {
                let nt = grammar.pretty_nt(nonterminal);
                if sym.family.is_empty() {
                    format!("{nt} -> ε<br/>{}", sym.span)
                } else {
                    format!("{nt}{}", sym.span)
                }
            }
        },
        Node::Intermediate(inter) => match label_style {
            PackedSppfLabelStyle::Compact => {
                format!(
                    "Int {}•{}<br/>{}",
                    inter.slot.prod, inter.slot.dot, inter.span
                )
            }
            PackedSppfLabelStyle::Verbose => {
                let prod = &grammar.productions[inter.slot.prod];
                let lhs = grammar.pretty_nt(prod.lhs);
                let mut rhs_parts = Vec::new();
                for (i, sym) in prod.rhs.iter().enumerate() {
                    if i == inter.slot.dot {
                        rhs_parts.push("•".to_string());
                    }
                    rhs_parts.push(grammar.pretty_sym(sym));
                }
                if inter.slot.dot == prod.rhs.len() {
                    rhs_parts.push("•".to_string());
                }
                let rhs = rhs_parts.join(" ");
                format!("{lhs} -> {rhs}<br/>{}", inter.span)
            }
        },
    }
}

pub(super) fn packed_node_label<T: TokenKind>(
    parent: &Node<T>,
    packed: &Packed,
    grammar: &Grammar<T>,
    label_style: PackedSppfLabelStyle,
) -> String {
    let pivot = packed.pivot;
    match packed.prod {
        PackedProd::TerminalLeaf => unreachable!("TerminalLeaf packed nodes are filtered out"),
        PackedProd::Normal(prod_idx) => match label_style {
            PackedSppfLabelStyle::Compact => {
                let parent_hint = match parent {
                    Node::Symbol(sym) => match sym.sym {
                        Symbol::T(_) => "T",
                        Symbol::N(_) => "N",
                    },
                    Node::Intermediate(_) => "I",
                };
                format!("Packed {parent_hint}#{prod_idx}<br/>k={pivot}")
            }
            PackedSppfLabelStyle::Verbose => {
                let prod = &grammar.productions[prod_idx];
                let lhs = grammar.pretty_nt(prod.lhs);
                let rhs = if prod.rhs.is_empty() {
                    "ε".to_string()
                } else {
                    prod.rhs
                        .iter()
                        .map(|s| grammar.pretty_sym(s))
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                format!("{lhs} -> {rhs}<br/>pivot={pivot}")
            }
        },
    }
}

pub(super) fn escape_mermaid_label(s: &str) -> String {
    // Mermaid node labels are emitted inside `["..."]`. Keep this minimal and deterministic:
    // - escape quotes (so we don't terminate the label),
    // - normalize newlines (so snapshots are stable and diagrams remain readable).
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '\r' => {}
            '\n' => out.push_str("<br/>"),
            _ => out.push(ch),
        }
    }
    out
}
